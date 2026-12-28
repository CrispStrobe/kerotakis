//! The `.lab` script grammar: one line, one bench command.
//!
//! This lives in the core so that every client runs the *same* lessons —
//! the CLI, the wasm build, and anything later. A lesson is data, and its
//! grammar is part of the engine rather than of one front end.

use crate::i18n::Locale;
use crate::material::{self, MaterialBasis, MaterialRecipe};
use crate::ops::{Compare, Endpoint, Instrument, Operator};
use crate::refusal::Refusal;
use crate::species::{self, SpeciesData, SpeciesId};
use crate::units::{Grams, Joules, Kelvin, Liters, Moles, Pascal};
use crate::vessel::{VesselId, VESSEL_KINDS};

mod aliases;

pub(crate) use aliases::is_canonical_word;
use aliases::{alias_index, split_aliases};
pub use aliases::{
    canonical_line_in, example_in, instrument_by_word, is_canonical_verb, GAS_TEST_WORDS,
    GRAMMAR_WORDS, HEAT_SOURCE_WORDS, INSTRUMENT_WORDS, SESSION_WORDS, VERBS, VERB_SPELLINGS,
    VERB_SYNONYMS,
};

/// One line as the bench understood it: the canonical English form to
/// log, and the operator it makes.
#[derive(Debug, Clone, PartialEq)]
pub struct Command {
    /// What to echo, log and save. Always canonical, whatever was typed.
    pub canonical: String,
    /// `None` for a blank line, a comment, or a word the shell answers.
    pub operator: Option<Operator>,
}

/// Normalize only the ingredient argument of commands that carry species.
/// Names must never rewrite vessel identifiers, filenames or unrelated words.
fn canonical_ingredient_line(line: &str) -> Option<String> {
    let words: Vec<&str> = line.split_whitespace().collect();
    let position = match words.first().copied()? {
        "stock" => 1,
        "add" | "grind" | "titrate" => 2,
        "extract" => 3,
        _ => return None,
    };
    let mut selected = None;
    for (alias, canonical) in species::curated_input_aliases() {
        let tokens: Vec<&str> = alias.split_whitespace().collect();
        let end = position + tokens.len();
        if words.get(position..end) == Some(tokens.as_slice())
            && selected.is_none_or(|(width, _)| tokens.len() > width)
        {
            selected = Some((tokens.len(), canonical));
        }
    }
    // Generated spellings, only where the typed word is not already an
    // exact species key, material or nuclide: exact identities win.
    let typed = words.get(position).copied()?;
    let mut exact: Option<bool> = None;
    for (tokens, canonical) in species::input_alias_tokens() {
        let end = position + tokens.len();
        if words.get(position..end) != Some(tokens.as_slice())
            || selected.is_some_and(|(width, _)| tokens.len() <= width)
        {
            continue;
        }
        // Checked only when a one-word alias actually matches, so ordinary
        // lines pay nothing for it.
        if tokens.len() == 1
            && *exact.get_or_insert_with(|| {
                species::lookup_key(typed).is_some()
                    || material::lookup_input(typed, None).is_some()
                    || crate::nuclide::lookup_notation(typed).is_some()
            })
        {
            continue;
        }
        selected = Some((tokens.len(), *canonical));
    }
    let (width, canonical) = selected?;
    let mut rewritten = words[..position].to_vec();
    rewritten.push(canonical);
    rewritten.extend_from_slice(&words[position + width..]);
    Some(rewritten.join(" "))
}

/// A comment starts at a token boundary. Embedded hashes (SMILES C#N,
/// for example) remain part of the argument, including session commands.
fn without_inline_comment(line: &str) -> &str {
    let mut follows_space = true;
    for (index, character) in line.char_indices() {
        if character == '#' && follows_space {
            return &line[..index];
        }
        follows_space = character.is_whitespace();
    }
    line
}

/// Parse one line typed in `locale`.
///
/// The alias rewrite is tried first and the raw line second, so an alias
/// can never take a meaning English already had — a word that collides
/// is dropped when the index is built, and if a rewritten line does not
/// parse the untouched one still gets its turn.
pub fn parse_command(line: &str, locale: Locale) -> Result<Command, ParseError> {
    // A full comment is a preserved no-op in saved command history. Strip
    // trailing comments only from executable input, before alias rewriting.
    if line.trim_start().starts_with('#') {
        return Ok(replayable_command(line, None));
    }
    let line = without_inline_comment(line);
    let translated = canonical_line_in(line, locale);
    let candidate = translated.as_deref().unwrap_or(line);
    let ingredient = canonical_ingredient_line(candidate);
    let attempt = ingredient.as_deref().unwrap_or(candidate);
    match parse_op_typed(attempt) {
        Ok(operator) => Ok(replayable_command(attempt, operator)),
        Err(error) if translated.is_some() || ingredient.is_some() => match parse_op_typed(line) {
            Ok(operator) => {
                let fallback = canonical_ingredient_line(line);
                Ok(replayable_command(
                    fallback.as_deref().unwrap_or(line),
                    operator,
                ))
            }
            Err(_) => Err(localised(error, locale)),
        },
        Err(error) => Err(localised(error, locale)),
    }
}

/// Material names alone select a current default; saved commands must retain
/// the same revision that the typed operator already pins.
fn replayable_command(line: &str, operator: Option<Operator>) -> Command {
    let canonical = if let Some(Operator::AddMaterial {
        material,
        recipe_version,
        ..
    }) = &operator
    {
        let mut words: Vec<String> = line.split_whitespace().map(str::to_string).collect();
        words[2] = format!("{material}@{recipe_version}");
        words.join(" ")
    } else if let Some(Operator::StockShelf { key, .. }) = &operator {
        if material::lookup_input(key, None).is_some() {
            let mut words: Vec<String> = line.split_whitespace().map(str::to_string).collect();
            words[1] = key.clone();
            words.join(" ")
        } else {
            line.trim().to_string()
        }
    } else {
        line.trim().to_string()
    };
    Command {
        canonical,
        operator,
    }
}

/// Migrate a pre-revision saved command using reviewed historical defaults.
/// Resolve archived aliases before today's parser: a changed default may no
/// longer accept an old alias or amount unit. Explicit pins keep their meaning.
pub fn parse_legacy_command(line: &str, locale: Locale) -> Result<Command, ParseError> {
    let localized = canonical_line_in(line, locale);
    let input = localized.as_deref().unwrap_or(line);
    let words: Vec<&str> = input.split_whitespace().collect();
    let ingredient = match words.first().copied() {
        Some("add") => Some(2),
        Some("stock") => Some(1),
        _ => None,
    };
    if let Some(index) = ingredient.filter(|index| words.len() > *index + 1) {
        // Migration must retain the normal parser's pure-species priority.
        // This also protects a future archive from names claimed before it existed.
        if !words[index].contains('@')
            && (species::lookup_key(words[index]).is_some()
                || (words.first() == Some(&"add")
                    && crate::nuclide::lookup_notation(words[index]).is_some()))
        {
            return parse_command(line, locale);
        }
        if !words[index].contains('@') {
            for end in (index + 1..words.len()).rev() {
                if let Some(recipe) = material::lookup_legacy(&words[index..end].join(" "), None) {
                    let mut pinned: Vec<String> = words[..index]
                        .iter()
                        .map(|word| (*word).to_string())
                        .collect();
                    pinned.push(material::revision_key(&recipe));
                    pinned.extend(words[end..].iter().map(|word| (*word).to_string()));
                    return parse_command(&pinned.join(" "), Locale::EN);
                }
            }
        }
    }
    parse_command(line, locale)
}

/// The word THIS locale shows for a canonical verb: the first alias its
/// translator listed that still resolves back to the verb.
///
/// `Locale::section` sorts, so the answer is the same on every run and in
/// every host. `None` for English, and for a verb the catalogue has not
/// been given a word for — in both cases the canonical verb is the only
/// name there is, and the caller should keep it.
fn first_verb_alias(verb: &str, locale: Locale) -> Option<String> {
    let index = alias_index(locale);
    let rows = locale.section("script-verb");
    let list: &'static str = rows.iter().find(|(canonical, _)| *canonical == verb)?.1;
    split_aliases(list)
        .find(|alias| index.verbs.get(&alias.to_lowercase()).map(String::as_str) == Some(verb))
        .map(str::to_string)
}

/// The unknown-verb refusal, in the learner's language.
///
/// The English says "try 'help'", and a learner who has just typed a
/// German word has no reason to expect an English help screen to answer
/// them — so the German names the verbs themselves. Every other refusal
/// is left as it is: they are about a number or a name, not about the
/// vocabulary, and translating a grammar's whole error surface is a
/// different job from letting a learner type their own words.
fn localised(error: ParseError, locale: Locale) -> ParseError {
    if locale.is_english() {
        return error;
    }
    // On the KEY, not on the English. This used to read the sentence back
    // — `detail.strip_prefix("usage: ")` — which is the same
    // prose-scraping GUI-125 removed from the equation rail, and it only
    // worked because the English happened to start with a known word.
    let Some(refusal) = error.refusal.clone() else {
        return error;
    };
    let refusal = match refusal.key {
        // The verb list depends on the reader, so it is built here rather
        // than where the refusal was written: `zugeben (add)`.
        "error.unknown-command" => {
            let word = refusal.params.get("word").cloned().unwrap_or_default();
            let mut verbs: Vec<String> = VERBS
                .iter()
                .map(|(verb, _)| match first_verb_alias(verb, locale) {
                    Some(alias) => format!("{alias} ({verb})"),
                    None => (*verb).to_string(),
                })
                .collect();
            verbs.sort_unstable();
            Refusal::new(
                "script.unknown-verb",
                "unknown command '{word}' — the bench knows these verbs: {verbs}",
            )
            .with("word", word)
            .with("verbs", verbs.join(", "))
        }
        // `bad {what} '{raw}'` carries an English noun — `fraction`,
        // `energy`, `step count`. `[syntax]` already names several of
        // them for the usage lines, so the same table answers here; a
        // noun it has no row for stays English, per string.
        "error.bad-quantity" => {
            let what = refusal.params.get("what").cloned().unwrap_or_default();
            let raw = refusal.params.get("raw").cloned().unwrap_or_default();
            let shown = locale
                .lookup(&format!("syntax.{what}"))
                .map(str::to_string)
                .unwrap_or(what);
            Refusal::new("error.bad-quantity", "bad {what} '{raw}'")
                .with("what", shown)
                .with("raw", raw)
        }
        "error.usage" => {
            let form = refusal.params.get("form").cloned().unwrap_or_default();
            usage(localised_form(&form, locale))
        }
        _ => refusal,
    };
    ParseError {
        kind: error.kind,
        detail: refusal.render(locale),
        refusal: Some(refusal),
    }
}

/// A usage FORM with the reader's words in it.
///
/// Two substitutions and no more: the verb, which #726 showed is the
/// part that actively misleads — `ajouter v1` answering `usage: add …`
/// names a word French never asks for — and each simple
/// `<metavariable>`, from the catalogue's `[syntax]` section.
///
/// Everything else is left exactly as it is. `<mol|g|mL>` is a list of
/// literal tokens the learner types, `[max <n>]` is grammar, and
/// `<ph <target> | pe <op> <value> | colour persists>` is a nested
/// construct — translating any of them would describe a command the
/// bench does not accept. A metavariable with no row is left in English,
/// per string and never per language, so a half-filled `[syntax]` reads
/// half in the reader's language rather than not at all.
fn localised_form(form: &str, locale: Locale) -> String {
    let (verb, tail) = form.split_once(' ').unwrap_or((form, ""));
    let verb = first_verb_alias(verb, locale).unwrap_or_else(|| verb.to_string());
    if tail.is_empty() {
        return verb;
    }
    let mut out = String::with_capacity(form.len());
    out.push_str(&verb);
    out.push(' ');
    let mut rest = tail;
    while let Some(open) = rest.find('<') {
        out.push_str(&rest[..open]);
        let after = &rest[open + 1..];
        match after.find('>') {
            // A simple name and nothing else: `<vessel>`, `<species>`.
            // Anything with a space, a pipe or another `<` inside is
            // grammar rather than a word, and is left alone.
            Some(close)
                if !after[..close].is_empty()
                    && after[..close]
                        .chars()
                        .all(|c| c.is_ascii_lowercase() || c == '-') =>
            {
                let name = &after[..close];
                // `lookup` hands back `&'static str` and `name` borrows
                // the form, so the two cannot share an `unwrap_or`.
                let shown = locale.lookup(&format!("syntax.{name}"));
                out.push('<');
                out.push_str(shown.unwrap_or(name));
                out.push('>');
                rest = &after[close + 1..];
            }
            _ => {
                out.push('<');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

/// `usage: …`, as a refusal rather than a finished sentence.
///
/// The FORM is canonical syntax and travels as a hole: `localised` puts
/// the reader's word for the verb and for each `<metavariable>` into it,
/// so a language needs one row for the framing word and one per
/// metavariable — not one per verb. A verb added later needs no new
/// translation at all, which is the property the rest of this surface
/// has and a table of twenty whole sentences would not.
fn usage(form: impl Into<String>) -> Refusal {
    Refusal::new("error.usage", "usage: {form}").with("form", form.into())
}

/// The one usage line for `titrate`, kept in one place now that the verb
/// has three endpoints (EXP-39).
/// The FORM only: `usage(…)` adds the framing word, in the reader's
/// language.
const TITRATE_USAGE_FORM: &str = "titrate <vessel> <titrant> [<c>M] <step><mL|L> until \
                                  <ph <target> | pe <op> <value> | colour persists> [max <n>]";

/// Refuse a number the operator log could not carry.
///
/// Rust parses `1e999` into `f64::INFINITY` without complaint and serde_json
/// refuses to write it, so a titration with an infinite target would run and
/// then make the bench unable to save itself. The grammar fuzz target found
/// this on the endpoint arm; the pH arm had the same hole since CAP-12.
/// KID-1: what to say when a name resolves to nothing.
///
/// The old text was `unknown species or material 'vinegar' (see 'species')`
/// — and `species` lists species only, so a newcomer looking for a household
/// bottle was sent to the one command that could not show it. The shelf has
/// two halves; the message now names both, and offers the closest thing it
/// actually holds.
pub fn unknown_ingredient(name: &str) -> Refusal {
    // "Copper carbonate" on a school shelf is basic copper carbonate,
    // Cu2(OH)2CO3 (malachite). Neutral CuCO3 is not that powder: NBS
    // NSRDS-NBS 30 (Stern & Weise 1969) records that its decomposition
    // pressures have never been measured, and the bench has no data for it.
    // Silently reading `CuCO3` as malachite would be wrong by a factor of
    // two in copper for any amount given in moles, so the spelling is
    // refused with the substance it almost certainly means named.
    if name == "CuCO3" {
        return Refusal::new(
            "error.unknown-ingredient-basic-copper-carbonate",
            "unknown species or material '{name}': the green 'copper carbonate' of a school shelf is basic copper carbonate, Cu2(OH)2CO3 (malachite), which this bench has as 'malachite' — one formula unit of it holds two copper atoms, so convert an amount in moles before using it",
        )
        .with("name", name);
    }
    match nearest_ingredient(name) {
        Some(hit) => Refusal::new(
            "error.unknown-ingredient-did-you-mean",
            "unknown species or material '{name}' — did you mean '{hit}'? \
             ('species' lists the pure substances, 'materials' the household \
             and school bottles, 'find {name}' searches both)",
        )
        .with("name", name)
        .with("hit", hit),
        None => Refusal::new(
            "error.unknown-ingredient",
            "unknown species or material '{name}' \
             ('species' lists the pure substances, 'materials' the household \
             and school bottles, 'find <word>' searches both)",
        )
        .with("name", name),
    }
}

/// The closest name the shelf actually carries, or nothing rather than a
/// guess: a suggestion further than a third of the query's length away is
/// noise, and noise in an error message is worse than silence.
///
/// `BRD-002`'s cabinet search answers this question already, and it answers
/// it better than a distance ever could — `vinegar` is not a typo for
/// `white_vinegar_5_percent`, it is a *substring* of it, and every learner
/// who reaches for the shorter word means the longer one. So the search
/// runs first, and edit distance is only the fallback for a genuine
/// misspelling like `watr`.
fn nearest_ingredient(name: &str) -> Option<String> {
    if let Some(hit) = crate::cabinet::search(name, 1).into_iter().next() {
        return Some(hit.key);
    }
    let query = name.to_lowercase();
    let budget = (query.chars().count() / 3).clamp(1, 5);
    let mut best: Option<(usize, String)> = None;
    let mut consider = |candidate: &str| {
        let distance = edit_distance(&query, &candidate.to_lowercase());
        if distance <= budget && best.as_ref().is_none_or(|(d, _)| distance < *d) {
            best = Some((distance, candidate.to_string()));
        }
    };
    for data in species::REGISTRY {
        consider(data.key);
    }
    for recipe in material::all() {
        consider(&recipe.canonical_key);
    }
    best.map(|(_, hit)| hit)
}

/// Levenshtein distance over chars, two rows at a time. Small inputs only —
/// this runs once, on the error path.
fn edit_distance(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut previous: Vec<usize> = (0..=b.len()).collect();
    let mut current = vec![0usize; b.len() + 1];
    for (i, ca) in a.chars().enumerate() {
        current[0] = i + 1;
        for (j, cb) in b.iter().enumerate() {
            let substitution = previous[j] + usize::from(ca != *cb);
            current[j + 1] = substitution.min(previous[j + 1] + 1).min(current[j] + 1);
        }
        std::mem::swap(&mut previous, &mut current);
    }
    previous[b.len()]
}

fn finite(value: f64, what: &str) -> Result<(), Refusal> {
    if value.is_finite() {
        Ok(())
    } else {
        Err(Refusal::new(
            "error.not-finite",
            "{what} must be a finite number — '{value}' cannot be written to \
             the operator log the bench saves itself with",
        )
        .with("what", what)
        .with_number("value", value.to_string()))
    }
}

/// The widest a *logarithmic* endpoint can sensibly be.
///
/// pH and pe are exponents. A pH of 6.7e49 is not a strong acid, it is a
/// number that got into a chemistry slot, and carrying it costs precision
/// in the operator log for no chemistry at all — the grammar fuzz target
/// produced exactly that. Ten to the ninety-ninth is already far past
/// anything an aqueous solver represents, so the range is generous and
/// the refusal is about arithmetic, not about taste.
const LOG_SCALE_LIMIT: f64 = 99.0;

fn log_scale(value: f64, what: &str) -> Result<(), Refusal> {
    finite(value, what)?;
    if value.abs() <= LOG_SCALE_LIMIT {
        Ok(())
    } else {
        Err(Refusal::new(
            "error.log-scale-out-of-range",
            "{what} must lie within ±{limit} — {value} is an exponent no \
             aqueous solver represents",
        )
        .with("what", what)
        .with_number("limit", LOG_SCALE_LIMIT.to_string())
        .with_number("value", value.to_string()))
    }
}

/// The pH slot's filler for the endpoints that do not consult it. Neutral
/// rather than a sentinel: `Operator::Titrate::target_ph` stays an ordinary
/// finite pH so the operator log stays plain JSON.
const NEUTRAL_PH: f64 = 7.0;

/// Stable parse failure classes for corpus coverage and clients. The legacy
/// `parse_op` API remains source-compatible; new callers should prefer
/// `parse_op_typed` when the reason is part of their data contract.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ParseErrorKind {
    UnknownSpecies,
    UnknownReaction,
    InvalidSyntax,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{detail}")]
pub struct ParseError {
    pub kind: ParseErrorKind,
    pub detail: String,
    /// The same refusal as a key and its holes, for a reader who is not
    /// English.
    ///
    /// `detail` is its English rendering, so there is one sentence and
    /// not two — the shape `Event::Inert` has carried since I18N-8.
    ///
    /// Always `Some` from `parse_op_typed`: every refusal this grammar
    /// writes carries a key, and a test below keeps it that way.
    pub refusal: Option<Refusal>,
}

pub fn parse_op_typed(line: &str) -> Result<Option<Operator>, ParseError> {
    let line = without_inline_comment(line);
    let ingredient = canonical_ingredient_line(line);
    let line = ingredient.as_deref().unwrap_or(line);
    let words = line.split_whitespace().collect::<Vec<_>>();
    let kind = match words.as_slice() {
        ["add", _, species, ..]
            if species::lookup_key(species).is_none()
                && crate::nuclide::lookup_notation(species).is_none()
                && material::lookup_input(species, None).is_none()
                && crate::solution_stock::lookup_stock(species).is_none() =>
        {
            ParseErrorKind::UnknownSpecies
        }
        // BRD-002: `stock` names a shelf entry in the same vocabulary
        // `add` does, so an unknown one fails the same way.
        ["stock", key, ..]
            if species::lookup_key(key).is_none()
                && material::lookup_input(key, None).is_none() =>
        {
            ParseErrorKind::UnknownSpecies
        }
        ["react", _, reaction, ..]
            if !crate::curated::ORG_REACTIONS
                .iter()
                .any(|candidate| candidate.name == *reaction) =>
        {
            ParseErrorKind::UnknownReaction
        }
        _ => ParseErrorKind::InvalidSyntax,
    };
    parse_op_untyped(line).map_err(|refusal| ParseError {
        kind,
        detail: refusal.render(Locale::EN),
        refusal: Some(refusal),
    })
}

/// Compatibility parser. Prefer [`parse_op_typed`] when callers must retain a
/// machine-readable distinction between an unknown identity and bad grammar.
pub fn parse_op(line: &str) -> Result<Option<Operator>, String> {
    parse_op_typed(line).map_err(|error| error.detail)
}

fn parse_op_untyped(line: &str) -> Result<Option<Operator>, Refusal> {
    let line = line.trim();
    if line.is_empty() || line.starts_with('#') {
        return Ok(None);
    }
    let words: Vec<&str> = line.split_whitespace().collect();
    // Fixed-arity commands must consume the whole line. A valid prefix is
    // not a valid command when extra instructions would be silently ignored.
    let max_words = match words[0] {
        "new" | "ignite" | "open" | "look" | "observe" | "smell" | "waft" | "taste" | "feel"
        | "particles" | "zoom" | "chromatograph" | "skim" | "burn_spoon" | "stopper" => Some(2),
        "wait" | "react" | "stock" | "cool" | "filter" | "magnet" | "evaporate" | "drain"
        | "measure" | "test" | "cell" | "dilute" | "plug" | "dip" => Some(3),
        "voltmeter" => Some(5),
        "decant" | "pour" | "electrolyse" | "electrolyze" | "grind" | "irradiate"
        | "collect_gas" | "pour_gas" | "wipe" => Some(4),
        "centrifuge" => Some(6),
        _ => None,
    };
    if max_words.is_some_and(|max| words.len() > max) {
        return Err(usage(format!("{}: unexpected trailing words", words[0])));
    }
    let op = match words[0] {
        // Session commands: they ask the SHELL something, not the bench,
        // so they are not operators and never enter the log. `particles`
        // used to be among them and is now an operator — it asks the
        // VESSEL what is in it, which is a bench question, and keeping it
        // here meant no script could pose it.
        "register" | "inspect" | "explain" | "species" | "help" | "structure" | "identify"
        | "coverage" => return Ok(None),
        // `react v1 esterification` — apply a named curated organic
        // transformation. The name is checked here so a typo fails at
        // parse time, with the shelf listed.
        "react" => {
            if words.len() < 3 {
                return Err(usage(
                    "react <vessel> <reaction> (see curated::ORG_REACTIONS)",
                ));
            }
            let vessel = parse_vessel(words[1])?;
            let name = words[2];
            if !crate::curated::ORG_REACTIONS.iter().any(|r| r.name == name)
                && !crate::selectivity::is_selectivity_verb(name)
            {
                let mut known: Vec<&str> = crate::curated::ORG_REACTIONS
                    .iter()
                    .map(|r| r.name)
                    .collect();
                known.push(crate::selectivity::VERB_NAME);
                return Err(Refusal::new(
                    "error.unknown-reaction",
                    "unknown reaction '{name}' — curated: {known}",
                )
                .with("name", name)
                .with("known", known.join(", ")));
            }
            Operator::React {
                vessel,
                reaction: name.to_string(),
            }
        }
        "new" => match words.get(1) {
            None => Operator::NewVessel { kind: None },
            Some(kind) => {
                let family = crate::vessel::glassware_family(kind);
                if !VESSEL_KINDS.iter().any(|(k, _)| *k == family) {
                    let known: Vec<&str> = crate::vessel::VESSEL_KINDS
                        .iter()
                        .map(|(k, _)| *k)
                        .collect();
                    return Err(Refusal::new(
                        "error.unknown-vessel-kind",
                        "unknown vessel kind '{kind}' — known: {known}",
                    )
                    .with("kind", kind)
                    .with("known", known.join(", ")));
                }
                Operator::NewVessel {
                    kind: Some((*kind).to_string()),
                }
            }
        },
        "wall" => {
            let syntax = || usage("wall <vessel> auto|<capacity>J/K");
            if words.len() != 3 {
                return Err(syntax());
            }
            let joules_per_k = if words[2] == "auto" {
                None
            } else {
                Some(
                    words[2]
                        .strip_suffix("J/K")
                        .and_then(|n| n.parse::<f64>().ok())
                        .filter(|c| crate::vessel::valid_wall_capacity(*c))
                        .ok_or_else(syntax)?,
                )
            };
            Operator::CalibrateWall {
                vessel: parse_vessel(words[1])?,
                joules_per_k,
            }
        }
        "remove" => {
            if words.len() != 2 {
                return Err(usage("remove <vessel>"));
            }
            Operator::RemoveVessel {
                vessel: parse_vessel(words[1])?,
            }
        }
        // `remove` takes the empty glassware off the bench; `discard` is
        // what makes it empty. They were one word short of each other for
        // a long time, and the missing one is this.
        "discard" => {
            if words.len() != 2 {
                return Err(usage("discard <vessel>"));
            }
            Operator::Discard {
                vessel: parse_vessel(words[1])?,
            }
        }
        "add" => {
            if words.len() < 4 {
                return Err(usage(
                    "add <vessel> <species> <amount><mol|g|mL> [<n>%|<n>M] [@ <T>C]",
                ));
            }
            let vessel = parse_vessel(words[1])?;
            // EXP-49: El-A notation with a curated nuclide entry routes
            // to the tracer ledger, not the chemical registry.
            if !words[2].contains('@') && crate::nuclide::lookup_notation(words[2]).is_some() {
                if words.len() != 4 {
                    return Err(usage("add <vessel> <nuclide> <amount>mol"));
                }
                let amount = words[3];
                let moles = amount
                    .strip_suffix("mol")
                    .and_then(|v| v.parse::<f64>().ok())
                    .ok_or_else(|| {
                        Refusal::new(
                            "error.nuclide-takes-moles",
                            "nuclide amounts are stated in moles (got '{amount}') — \
                             tracer scale, e.g. 1e-9mol",
                        )
                        .with("amount", amount)
                    })?;
                finite(moles, "tracer amount")?;
                return Ok(Some(Operator::SpikeNuclide {
                    vessel,
                    nuclide: words[2].to_string(),
                    moles: Moles(moles),
                }));
            }
            // E1: a listed shelf stock (`hydrochloric_acid_37_percent`) or a
            // species followed by a concentration (`HCl 10mL 37%`) is a
            // solution: the solute and its water, pinned here.
            let stock = crate::solution_stock::lookup_stock(words[2]);
            let solution = match stock {
                Some(stock) => Some((
                    species::lookup_key(&stock.species)
                        .ok_or_else(|| unknown_ingredient(&stock.species))?,
                    stock.concentration(),
                    0,
                )),
                None => match species::lookup_key(words[2]).filter(|_| !words[2].contains('@')) {
                    Some(data) => crate::solution_stock::parse_concentration(&words[4..])?
                        .map(|(concentration, used)| (data, concentration, used)),
                    None => None,
                },
            };
            if let Some((data, concentration, used)) = solution {
                let portion = crate::solution_stock::resolve(data, words[3], concentration)?;
                Operator::AddSolution {
                    vessel,
                    solute: SpeciesId::new(data.key),
                    solute_moles: Moles(portion.solute_moles),
                    water_moles: Moles(portion.water_moles),
                    label: portion.label,
                    density_basis: portion.density_basis,
                    at: parse_at(&words[4 + used..])?,
                }
            } else if let Some(data) =
                species::lookup_key(words[2]).filter(|_| !words[2].contains('@'))
            {
                Operator::Add {
                    vessel,
                    species: SpeciesId::new(data.key),
                    moles: parse_amount_at(words[3], data, parse_at(&words[4..])?)?,
                    at: parse_at(&words[4..])?,
                }
            } else if let Some(recipe) = material::lookup_input(words[2], None) {
                let total_amount = parse_material_amount(words[3], &recipe)?;
                Operator::AddMaterial {
                    vessel,
                    material: recipe.canonical_key.clone(),
                    recipe_id: recipe.id,
                    recipe_version: recipe.version,
                    total_amount,
                    basis: recipe.basis,
                    sample_seed: 0,
                    at: parse_at(&words[4..])?,
                }
            } else {
                return Err(unknown_ingredient(words[2]));
            }
        }
        // BRD-002: `stock NaCl 0.5mol` / `stock vinegar 250mL` — fill one
        // bottle to a finite level. The amount goes through exactly the
        // same reader `add` uses, so a bottle and the dispenses against it
        // are counted in one unit and no conversion is invented here.
        "stock" => {
            if words.len() < 3 {
                return Err(usage("stock <species|material> <amount><mol|g|mL>"));
            }
            let (key, amount) = if let Some(data) =
                species::lookup_key(words[1]).filter(|_| !words[1].contains('@'))
            {
                (data.key.to_string(), parse_amount(words[2], data)?.0)
            } else if let Some(recipe) = material::lookup_input(words[1], None) {
                (
                    material::revision_key(&recipe),
                    parse_material_amount(words[2], &recipe)?,
                )
            } else {
                return Err(unknown_ingredient(words[1]));
            };
            Operator::StockShelf { key, amount }
        }
        "heat" | "cool" => {
            if words.len() < 3 {
                return Err(usage(format!("{} <vessel> <energy><J|kJ>", words[0])));
            }
            let vessel = parse_vessel(words[1])?;
            let energy = parse_energy(words[2])?;
            if words[0] == "heat" {
                // `heat v1 40kJ` names no apparatus and keeps its old
                // meaning exactly: the bench default, a laboratory burner.
                // `heat v1 40kJ on candle` (or `mit Kerze`) names one, and
                // what a named source changes is how hot it can get.
                let named = match &words[3..] {
                    [] => None,
                    [source] => Some(source),
                    [preposition, source]
                        if matches!(
                            preposition.to_ascii_lowercase().as_str(),
                            "on" | "with" | "auf" | "mit" | "über" | "ueber"
                        ) =>
                    {
                        Some(source)
                    }
                    _ => return Err(usage("heat <vessel> <energy><J|kJ> [on <source>]")),
                };
                let source = match named {
                    Some(word) => {
                        Some(crate::apparatus::HeatSource::by_name(word).ok_or_else(|| {
                            Refusal::new(
                                "error.unknown-heat-source",
                                "unknown heat source \"{word}\": try burner, candle or hotplate",
                            )
                            .with("word", word)
                        })?)
                    }
                    None => None,
                };
                Operator::Heat {
                    vessel,
                    energy,
                    source,
                }
            } else {
                Operator::Cool { vessel, energy }
            }
        }
        "wait" => {
            // `wait 30s` — the clock the rate experiments need.
            let seconds = match &words[1..] {
                [raw] => parse_duration_seconds(raw)?,
                [value, unit]
                    if value.parse::<f64>().is_ok()
                        && matches!(
                            unit.to_ascii_lowercase().as_str(),
                            "s" | "sec"
                                | "secs"
                                | "seconds"
                                | "min"
                                | "mins"
                                | "minutes"
                                | "h"
                                | "hr"
                                | "hours"
                        ) =>
                {
                    parse_duration_seconds(&format!("{value}{unit}"))?
                }
                _ => return Err(usage("wait <n><s|min|h>")),
            };
            Operator::Wait { seconds }
        }
        "ignite" => Operator::Ignite {
            vessel: parse_vessel(words.get(1).ok_or_else(|| usage("ignite <vessel>"))?)?,
        },
        "stir" => {
            if words.len() > 4 {
                return Err(usage("stir <vessel> [<rpm>rpm] [<duration><s|min>]"));
            }
            let vessel = parse_vessel(
                words
                    .get(1)
                    .ok_or_else(|| usage("stir <vessel> [<rpm>rpm] [<duration><s|min>]"))?,
            )?;
            let rpm = words.get(2).map_or(Ok(500.0), |raw| {
                raw.strip_suffix("rpm")
                    .unwrap_or(raw)
                    .parse::<f64>()
                    .map_err(|_| {
                        Refusal::new("error.bad-quantity", "bad {what} '{raw}'")
                            .with("what", "stir speed")
                            .with("raw", raw)
                    })
            })?;
            let seconds = words
                .get(3)
                .map_or(Ok(10.0), |raw| parse_duration_seconds(raw))?;
            Operator::Stir {
                vessel,
                rpm,
                seconds,
            }
        }
        "seal" => {
            if words.len() != 3 {
                return Err(usage("seal <vessel> <headspace-volume><mL|L>"));
            }
            Operator::Seal {
                vessel: parse_vessel(words[1])?,
                headspace_volume: parse_volume(words[2])?,
            }
        }
        "stopper" => {
            if words.len() != 2 {
                return Err(usage("stopper <vessel>"));
            }
            Operator::SetClosure {
                vessel: parse_vessel(words[1])?,
                closure: crate::vessel::MouthClosure::Stopper,
            }
        }
        "plug" => {
            if words.len() < 2 || words.len() > 3 {
                return Err(usage("plug <vessel> [cotton|stopper]"));
            }
            let closure = match words.get(2).copied().unwrap_or("cotton") {
                "cotton" | "cotton_plug" | "wool" => crate::vessel::MouthClosure::CottonPlug,
                "stopper" | "stopper_plug" => crate::vessel::MouthClosure::Stopper,
                other => {
                    return Err(Refusal::new(
                        "error.unknown-closure",
                        "unknown closure '{other}' — options: cotton, stopper",
                    )
                    .with("closure", other));
                }
            };
            Operator::SetClosure {
                vessel: parse_vessel(words[1])?,
                closure,
            }
        }
        "collect_gas" | "pour_gas" => {
            if words.len() < 3 || words.len() > 4 {
                return Err(usage("collect_gas|pour_gas <from> <to> [fraction]"));
            }
            let fraction = if let Some(raw) = words.get(3) {
                parse_fraction(raw)?
            } else {
                1.0
            };
            Operator::TransferGas {
                from: parse_vessel(words[1])?,
                to: parse_vessel(words[2])?,
                fraction,
                dense: words[0] == "pour_gas",
            }
        }
        "regulate" => {
            if words.len() != 4 {
                return Err(usage(
                    "regulate <vessel> <pressure><Pa|kPa|bar|atm> <initial-volume><mL|L>",
                ));
            }
            Operator::Regulate {
                vessel: parse_vessel(words[1])?,
                pressure: parse_pressure(words[2])?,
                initial_volume: parse_volume(words[3])?,
            }
        }
        "sweep" => {
            if words.len() != 3 {
                return Err(usage("sweep <vessel> <pressure><Pa|kPa|bar|atm>"));
            }
            Operator::Sweep {
                vessel: parse_vessel(words[1])?,
                pressure: parse_pressure(words[2])?,
            }
        }
        "open" => Operator::Open {
            vessel: parse_vessel(words.get(1).ok_or_else(|| usage("open <vessel>"))?)?,
        },
        "filter" => {
            if words.len() < 3 {
                return Err(usage("filter <from> <to>"));
            }
            Operator::Filter {
                from: parse_vessel(words[1])?,
                to: parse_vessel(words[2])?,
            }
        }
        "magnet" => {
            if words.len() < 3 {
                return Err(usage("magnet <from> <to>"));
            }
            Operator::Magnet {
                from: parse_vessel(words[1])?,
                to: parse_vessel(words[2])?,
            }
        }
        "evaporate" => {
            if words.len() < 3 {
                return Err(usage("evaporate <vessel> <fraction>"));
            }
            Operator::Evaporate {
                vessel: parse_vessel(words[1])?,
                fraction: parse_fraction(words[2])?,
            }
        }
        "decant" => {
            if words.len() < 4 {
                return Err(usage("decant <from> <to> <fraction>"));
            }
            Operator::Decant {
                from: parse_vessel(words[1])?,
                to: parse_vessel(words[2])?,
                fraction: parse_fraction(words[3])?,
            }
        }
        // `pour <from> <to> [fraction]`: the liquid of one vessel into
        // another, all of it unless a fraction is given. The same operator
        // as `decant`, so the solids stay behind and the heat and the
        // chemistry are the ones a decant already books.
        "pour" => {
            if words.len() < 3 {
                return Err(usage("pour <from> <to> [fraction]"));
            }
            let fraction = match words.get(3) {
                None => 1.0,
                Some(raw) => parse_fraction(raw)?,
            };
            Operator::Decant {
                from: parse_vessel(words[1])?,
                to: parse_vessel(words[2])?,
                fraction,
            }
        }
        "drain" => {
            if words.len() < 3 {
                return Err(usage("drain <from> <to>"));
            }
            Operator::Drain {
                from: parse_vessel(words[1])?,
                to: parse_vessel(words[2])?,
            }
        }
        "extract" => {
            if words.len() < 5 {
                return Err(usage(
                    "extract <from> <to> <solvent> <total-amount><mol|g|mL> [stages <n>]",
                ));
            }
            let solvent = SpeciesId::new(words[3]);
            let data = species::lookup(&solvent).ok_or_else(|| {
                Refusal::new(
                    "error.unknown-species",
                    "unknown species '{species}' — not in the registry",
                )
                .with("species", words[3])
            })?;
            let total_solvent = parse_amount(words[4], data)?;
            let stages = if words.len() == 5 {
                1
            } else if words.len() == 7 && words[5] == "stages" {
                words[6].parse::<u32>().map_err(|_| {
                    Refusal::new("error.bad-quantity", "bad {what} '{raw}'")
                        .with("what", "stage count")
                        .with("raw", words[6])
                })?
            } else {
                return Err(usage(
                    "extract <from> <to> <solvent> <total-amount><mol|g|mL> [stages <n>]",
                ));
            };
            if stages == 0 {
                return Err(Refusal::new(
                    "error.extract-needs-a-stage",
                    "extraction needs at least one stage",
                ));
            }
            Operator::Extract {
                from: parse_vessel(words[1])?,
                to: parse_vessel(words[2])?,
                solvent,
                total_solvent,
                stages,
            }
        }
        "distil" | "distill" => {
            if words.len() < 4 {
                return Err(usage(
                    "distil <from> <to> <fraction | energy J|kJ> [stages <n>]",
                ));
            }
            let (fraction, energy) = if let Some(kj) = words[3].strip_suffix("kJ") {
                let v: f64 = kj.parse().map_err(|_| {
                    Refusal::new("error.bad-quantity", "bad {what} '{raw}'")
                        .with("what", "energy")
                        .with("raw", words[3])
                })?;
                (None, Some(Joules(v * 1000.0)))
            } else if let Some(j) = words[3].strip_suffix('J') {
                let v: f64 = j.parse().map_err(|_| {
                    Refusal::new("error.bad-quantity", "bad {what} '{raw}'")
                        .with("what", "energy")
                        .with("raw", words[3])
                })?;
                (None, Some(Joules(v)))
            } else {
                let f: f64 = parse_fraction(words[3])?;
                (Some(f), None)
            };
            let stages = match &words[4..] {
                ["stages", n] => n.parse().map_err(|_| {
                    Refusal::new("error.bad-quantity", "bad {what} '{raw}'")
                        .with("what", "stage count")
                        .with("raw", n)
                })?,
                [] => 1,
                _ => {
                    return Err(Refusal::new(
                        "error.distil-only-stages-may-follow",
                        "after the amount, only `stages <n>` may follow",
                    ))
                }
            };
            Operator::Distil {
                from: parse_vessel(words[1])?,
                to: parse_vessel(words[2])?,
                fraction,
                energy,
                stages,
            }
        }
        // `look v1` — the youngest interaction there is.
        "look" | "observe" => Operator::Measure {
            vessel: parse_vessel(words.get(1).copied().unwrap_or("v1"))?,
            instrument: Instrument::Eyes,
        },
        "measure" => {
            if words.len() < 3 {
                return Err(usage("measure <vessel> <thermometer|balance|ph>"));
            }
            Operator::Measure {
                vessel: parse_vessel(words[1])?,
                instrument: match instrument_by_word(words[2]) {
                    Some(instrument) => instrument,
                    None => {
                        return Err(Refusal::new(
                            "error.unknown-instrument",
                            "unknown instrument '{name}'",
                        )
                        .with("name", words[2]))
                    }
                },
            }
        }
        // `smell v1` — waft, never huff. The taught technique is the verb.
        "smell" | "waft" => Operator::Smell {
            vessel: parse_vessel(words.get(1).copied().unwrap_or("v1"))?,
        },
        // `taste v1` and `feel v1`: bounded sensory teaching channels over
        // recognised food/drink and aqueous alkaline state. They read state
        // and refuse non-food or non-aqueous vessels locally.
        "taste" => Operator::Taste {
            vessel: parse_vessel(words.get(1).copied().unwrap_or("v1"))?,
        },
        "feel" => Operator::Feel {
            vessel: parse_vessel(words.get(1).copied().unwrap_or("v1"))?,
        },
        "skim" => Operator::SkimFoam {
            vessel: parse_vessel(words.get(1).copied().unwrap_or("v1"))?,
        },
        "wipe" => {
            if words.len() < 3 {
                return Err(usage("wipe <from> <to> [fraction]"));
            }
            let fraction = match words.get(3) {
                None => 1.0,
                Some(raw) => parse_fraction(raw)?,
            };
            Operator::WipeSurface {
                from: parse_vessel(words[1])?,
                to: parse_vessel(words[2])?,
                fraction,
            }
        }
        "dip" => {
            if words.len() < 3 {
                return Err(usage("dip <vessel> <water>"));
            }
            Operator::DipInWater {
                vessel: parse_vessel(words[1])?,
                water: parse_vessel(words[2])?,
            }
        }
        "burn_spoon" => Operator::BurnSpoon {
            vessel: parse_vessel(words.get(1).copied().unwrap_or("v1"))?,
        },
        // `test v1 pop` — apply a classical gas test to the headspace.
        // BRD-001: `particles` is an operator so a SCRIPT can ask what a
        // learner can ask in the REPL. `zoom` is the long-standing alias.
        "particles" | "zoom" => {
            let vessel = parse_vessel(words.get(1).copied().unwrap_or("v1"))?;
            Operator::Particles { vessel }
        }
        "test" => {
            let vessel = parse_vessel(words.get(1).copied().unwrap_or("v1"))?;
            let test_name = words
                .get(2)
                .copied()
                .ok_or_else(|| usage("test <vessel> pop|splint|limewater|litmus|blue_litmus"))?;
            let test = match test_name {
                "pop" => crate::gas_tests::GasTest::Pop,
                "splint" => crate::gas_tests::GasTest::GlowingSplint,
                "limewater" => crate::gas_tests::GasTest::Limewater,
                "litmus" => crate::gas_tests::GasTest::DampLitmus,
                "blue_litmus" => crate::gas_tests::GasTest::DampBlueLitmus,
                _ => {
                    return Err(Refusal::new(
                        "error.unknown-gas-test",
                        "unknown gas test '{name}' — options: pop, splint, limewater, litmus, blue_litmus",
                    )
                    .with("name", test_name));
                }
            };
            Operator::TestGas { vessel, test }
        }
        // `chromatograph v1` — inject the solution onto the column and
        // read the peak table. Sugar for `measure v1 chromatograph`,
        // first-class because running a separation is a verb in any lab.
        "chromatograph" => Operator::Measure {
            vessel: parse_vessel(words.get(1).copied().unwrap_or("v1"))?,
            instrument: Instrument::Chromatograph,
        },
        // `cell v1 v2` — touch the wires of two half-cells together and
        // read the voltmeter. Nothing flows; the reading is the prediction.
        "electrolyse" | "electrolyze" => {
            // `electrolyse v1 0.5A 600s` — a current and a clock, which is
            // exactly what the practical gives you.
            if words.len() < 4 {
                return Err(usage("electrolyse <vessel> <current>A <time><s|min|h>"));
            }
            let vessel = parse_vessel(words[1])?;
            let amps = parse_suffixed(words[2], &[("a", 1.0), ("ma", 1e-3), ("", 1.0)], "current")?;
            let seconds = parse_suffixed(
                words[3],
                &[
                    ("s", 1.0),
                    ("sec", 1.0),
                    ("secs", 1.0),
                    ("seconds", 1.0),
                    ("min", 60.0),
                    ("mins", 60.0),
                    ("minutes", 60.0),
                    ("h", 3600.0),
                    ("hr", 3600.0),
                    ("hours", 3600.0),
                    ("", 1.0),
                ],
                "time",
            )?;
            Operator::Electrolyse {
                vessel,
                amps,
                seconds,
            }
        }
        "voltmeter" if words.len() != 3 => {
            if words.len() != 5 || words[1] != "positive" || words[3] != "negative" {
                return Err(usage("voltmeter positive <vessel> negative <vessel>"));
            }
            Operator::Voltmeter {
                positive: parse_vessel(words[2])?,
                negative: parse_vessel(words[4])?,
            }
        }
        "cell" | "voltmeter" => {
            if words.len() < 3 {
                return Err(usage("cell <vessel> <vessel>"));
            }
            Operator::Cell {
                a: parse_vessel(words[1])?,
                b: parse_vessel(words[2])?,
            }
        }
        "grind" => {
            // `grind v1 NaCl 50um` — set particle size for heterogeneous rates
            if words.len() < 4 {
                return Err(usage("grind <vessel> <species> <diameter>um"));
            }
            let vessel = parse_vessel(words[1])?;
            let species_key = words[2];
            let _ = species::lookup_key(species_key).ok_or_else(|| {
                Refusal::new(
                    "error.unknown-species",
                    "unknown species '{species}' — not in the registry",
                )
                .with("species", species_key)
            })?;
            let diameter = parse_suffixed(
                words[3],
                &[("um", 1.0), ("μm", 1.0), ("mm", 1000.0), ("", 1.0)],
                "diameter",
            )?;
            Operator::Grind {
                vessel,
                species: SpeciesId::new(species_key),
                diameter_um: diameter,
            }
        }
        "centrifuge" => {
            if words.len() < 5 {
                return Err(usage("centrifuge <vessel> <rpm>rpm <time>s <radius>cm"));
            }
            Operator::Centrifuge {
                vessel: parse_vessel(words[1])?,
                rpm: parse_suffixed(words[2], &[("rpm", 1.0), ("", 1.0)], "rotation speed")?,
                seconds: parse_duration_seconds(words[3])?,
                rotor_radius_m: parse_suffixed(
                    words[4],
                    &[("mm", 0.001), ("cm", 0.01), ("m", 1.0), ("", 0.01)],
                    "rotor radius",
                )?,
                counterbalance_g: words
                    .get(5)
                    .map(|value| parse_suffixed(value, &[("g", 1.0), ("", 1.0)], "counterbalance"))
                    .transpose()?,
            }
        }
        "irradiate" => {
            // `irradiate v1 254nm 10W/m2` — turn on UV lamp
            if words.len() < 4 {
                return Err(usage("irradiate <vessel> <wavelength>nm <irradiance>W/m2"));
            }
            let vessel = parse_vessel(words[1])?;
            let wavelength = parse_suffixed(words[2], &[("nm", 1.0), ("", 1.0)], "wavelength")?;
            let irradiance = parse_suffixed(words[3], &[("w/m2", 1.0), ("", 1.0)], "irradiance")?;
            Operator::Irradiate {
                vessel,
                wavelength_nm: wavelength,
                irradiance_w_m2: irradiance,
            }
        }
        "dilute" => {
            if words.len() < 3 {
                return Err(usage("dilute <vessel> <volume><mL|L>"));
            }
            Operator::Dilute {
                vessel: parse_vessel(words[1])?,
                volume: parse_volume(words[2])?,
            }
        }
        "titrate" => {
            // titrate v1 NaOH 1mL until ph 7          (1 mol/L standard)
            // titrate v1 NaOH 0.1M 1mL until ph 7 max 200
            // titrate v1 KMnO4 0.02M 0.1mL until pe > 8       (EXP-39)
            // titrate v1 KMnO4 0.02M 0.1mL until colour persists
            //
            // The burette holds a *standard solution*, not the pure
            // substance: `<c>M` states its concentration, defaulting to
            // 1 mol/L — the convention every titration practical prints
            // on the bottle. (Delivering pure titrant by volume would
            // dose ~50× per mL for NaOH and leap the whole curve in one
            // step, which is what this grammar replaced.)
            if words.len() < 7 {
                return Err(usage(TITRATE_USAGE_FORM));
            }
            let vessel = parse_vessel(words[1])?;
            let titrant_key = words[2];
            let _ = species::lookup_key(titrant_key).ok_or_else(|| {
                Refusal::new(
                    "error.unknown-titrant",
                    "unknown species '{species}' (see 'species')",
                )
                .with("species", titrant_key)
            })?;
            let (concentration, rest) = match words[3].strip_suffix(['M', 'm']) {
                Some(c) if c.parse::<f64>().is_ok() => (c.parse::<f64>().unwrap(), &words[4..]),
                _ => (1.0, &words[3..]),
            };
            if concentration <= 0.0 {
                return Err(Refusal::new(
                    "error.titrant-concentration-positive",
                    "titrant concentration must be positive",
                ));
            }
            if rest.len() < 4 {
                return Err(usage(TITRATE_USAGE_FORM));
            }
            let step = parse_volume(rest[0])?;
            finite(step.0, "burette increment")?;
            finite(concentration, "titrant concentration")?;
            if rest[1] != "until" {
                return Err(usage(TITRATE_USAGE_FORM));
            }
            // EXP-39: three endpoints. `ph` is CAP-12's and keeps its
            // exact spelling and its exact meaning — a crossing, in
            // whichever direction the curve arrives from. The two redox
            // endpoints are inequalities, because past equivalence a
            // potential keeps climbing and a colour keeps standing.
            let (endpoint, target_ph, tail) = match rest[2] {
                "ph" => {
                    let target: f64 = rest[3]
                        .parse()
                        .map_err(|_| Refusal::new("error.bad-quantity", "bad {what} '{raw}'").with("what", "pH target").with("raw", rest[3]))?;
                    // `"1e999".parse::<f64>()` is `Ok(inf)`, and serde_json
                    // cannot write an infinity — so an endpoint like that
                    // parses, runs, and then produces an operator log the
                    // bench cannot save. The grammar fuzz target found it.
                    log_scale(target, "pH target")?;
                    (Endpoint::Ph, target, &rest[4..])
                }
                "pe" => {
                    if rest.len() < 5 {
                        return Err(usage(
                            "titrate <vessel> <titrant> [<c>M] <step> until \
                                    pe <op> <value> [max <n>], where <op> is > >= < <=",
                        ));
                    }
                    let compare = match rest[3] {
                        ">" | "above" => Compare::Above,
                        ">=" => Compare::AtLeast,
                        "<" | "below" => Compare::Below,
                        "<=" => Compare::AtMost,
                        other => {
                            return Err(Refusal::new(
    "error.not-a-comparison",
    "'{word}' is not a comparison — write `until pe > 8`, `>=`, `<` or `<=` (or the words `above`/`below`)",
).with("word", other))
                        }
                    };
                    let value: f64 = rest[4]
                        .parse()
                        .map_err(|_| Refusal::new("error.bad-quantity", "bad {what} '{raw}'").with("what", "pe target").with("raw", rest[4]))?;
                    log_scale(value, "pe target")?;
                    (Endpoint::Pe { compare, value }, NEUTRAL_PH, &rest[5..])
                }
                "colour" | "color" => {
                    let endpoint = match rest.get(3) {
                        Some(&"persists") => Endpoint::ColourPersists,
                        Some(&"disappears") => Endpoint::ColourDisappears,
                        _ => {
                            return Err(usage(
                                "titrate <vessel> <titrant> [<c>M] <step> until \
                                    colour persists|disappears [max <n>]",
                            ));
                        }
                    };
                    (endpoint, NEUTRAL_PH, &rest[4..])
                }
                other => {
                    return Err(Refusal::new(
    "error.not-an-endpoint",
    "'{word}' is not an endpoint — this bench titrates until `ph <target>`, `pe <op> <value>`, `colour persists` or `colour disappears`",
).with("word", other))
                }
            };
            let max_steps = match tail {
                ["max", n] => n.parse().map_err(|_| {
                    Refusal::new("error.bad-quantity", "bad {what} '{raw}'")
                        .with("what", "max step count")
                        .with("raw", n)
                })?,
                [] => 100,
                _ => {
                    return Err(Refusal::new(
                        "error.titrate-only-max-may-follow",
                        "after the endpoint, only `max <n>` may follow",
                    ))
                }
            };
            Operator::Titrate {
                vessel,
                titrant: SpeciesId::new(titrant_key),
                concentration,
                step,
                target_ph,
                max_steps,
                endpoint,
            }
        }
        "mix" => {
            // mix v1 0.5 v2 0.5 into v3
            if words.len() != 7 {
                return Err(usage(
                    "mix <vessel-a> <frac-a> <vessel-b> <frac-b> into <target>",
                ));
            }
            let a = parse_vessel(words[1])?;
            let fraction_a: f64 = parse_fraction(words[2])?;
            let b = parse_vessel(words[3])?;
            let fraction_b: f64 = parse_fraction(words[4])?;
            if words[5] != "into" {
                return Err(usage(
                    "mix <vessel-a> <frac-a> <vessel-b> <frac-b> into <target>",
                ));
            }
            let into = parse_vessel(words[6])?;
            Operator::Mix {
                a,
                b,
                into,
                fraction_a,
                fraction_b,
            }
        }
        "transport" => {
            // transport v1 v2 v3 from v4 to v5 steps 5 [courant 0.5]
            let from_pos = words.iter().position(|&w| w == "from");
            let to_pos = words.iter().position(|&w| w == "to");
            let steps_pos = words.iter().position(|&w| w == "steps");
            let (from_pos, to_pos, steps_pos) = match (from_pos, to_pos, steps_pos) {
                (Some(f), Some(t), Some(s)) => (f, t, s),
                _ => return Err(usage(
                    "transport <v1> [v2 ...] from <inlet> to <receiver> steps <n> [courant <f>] [drain|reservoir]",
                )),
            };
            if from_pos < 2 {
                return Err(Refusal::new(
                    "error.transport-needs-a-cell",
                    "transport needs at least one cell vessel before 'from'",
                ));
            }
            let chain: Vec<VesselId> = words[1..from_pos]
                .iter()
                .map(|w| parse_vessel(w))
                .collect::<Result<_, _>>()?;
            let inlet = parse_vessel(words.get(from_pos + 1).ok_or_else(|| {
                Refusal::new(
                    "error.transport-expected-inlet",
                    "expected inlet vessel after 'from'",
                )
            })?)?;
            let receiver = parse_vessel(words.get(to_pos + 1).ok_or_else(|| {
                Refusal::new(
                    "error.transport-expected-receiver",
                    "expected receiver vessel after 'to'",
                )
            })?)?;
            let steps: u32 = words
                .get(steps_pos + 1)
                .ok_or_else(|| {
                    Refusal::new(
                        "error.transport-expected-steps",
                        "expected step count after 'steps'",
                    )
                })?
                .parse()
                .map_err(|_| {
                    Refusal::new("error.bad-quantity", "bad {what} '{raw}'")
                        .with("what", "step count")
                        .with("raw", words.get(steps_pos + 1).unwrap_or(&""))
                })?;
            if to_pos != from_pos + 2 || steps_pos != to_pos + 2 {
                return Err(usage(
                    "transport <v1> [v2 ...] from <inlet> to <receiver> steps <n> [courant <f>] [drain|reservoir]",
                ));
            }
            // The inlet is a vessel on the bench, so by default it is a
            // finite feed debited by exactly what enters the column (TR-006:
            // an undebited inlet double-counted every species it supplied).
            // `drain` states that default explicitly; only a trailing
            // `reservoir` opts into an external constant-composition
            // boundary (a PHREEQC TRANSPORT boundary solution), which every
            // event then labels as a source term from outside the bench.
            let (tail, drain) = match &words[steps_pos + 2..] {
                [rest @ .., "drain"] => (rest, true),
                [rest @ .., "reservoir"] => (rest, false),
                rest => (rest, true),
            };
            let courant: f64 = match tail {
                [] => 1.0,
                ["courant", value] => value.parse().map_err(|_| {
                    Refusal::new("error.bad-quantity", "bad {what} '{raw}'")
                        .with("what", "Courant fraction")
                        .with("raw", value)
                })?,
                ["courant"] => {
                    return Err(Refusal::new(
                        "error.transport-expected-courant",
                        "expected Courant fraction after 'courant'",
                    ))
                }
                _ => return Err(usage(
                    "transport <v1> [v2 ...] from <inlet> to <receiver> steps <n> [courant <f>] [drain|reservoir]",
                )),
            };
            Operator::Transport {
                chain,
                inlet,
                receiver,
                steps,
                courant,
                drain,
            }
        }
        other => {
            return Err(Refusal::new(
                "error.unknown-command",
                "unknown command '{word}' (try 'help')",
            )
            .with("word", other))
        }
    };
    finite_operator_quantities(&op)?;
    Ok(Some(op))
}

// Exhaustive so a new operator cannot silently omit its numeric log fields.
// Physical ranges remain the bench's policy; this checks representability only.
fn finite_operator_quantities(op: &Operator) -> Result<(), Refusal> {
    let numbers = match op {
        Operator::Add { moles, at, .. } => [moles.0, at.map_or(0.0, |t| t.0), 0.0, 0.0],
        Operator::AddSolution {
            solute_moles,
            water_moles,
            at,
            ..
        } => [solute_moles.0, water_moles.0, at.map_or(0.0, |t| t.0), 0.0],
        Operator::AddMaterial {
            total_amount, at, ..
        } => [*total_amount, at.map_or(0.0, |t| t.0), 0.0, 0.0],
        Operator::StockShelf { amount, .. } => [*amount, 0.0, 0.0, 0.0],
        Operator::CalibrateWall { joules_per_k, .. } => {
            [joules_per_k.unwrap_or_default(), 0.0, 0.0, 0.0]
        }
        Operator::Heat { energy, .. } | Operator::Cool { energy, .. } => [energy.0, 0.0, 0.0, 0.0],
        Operator::Stir { rpm, seconds, .. } => [*rpm, *seconds, 0.0, 0.0],
        Operator::Seal {
            headspace_volume, ..
        } => [headspace_volume.0, 0.0, 0.0, 0.0],
        Operator::Regulate {
            pressure,
            initial_volume,
            ..
        } => [pressure.0, initial_volume.0, 0.0, 0.0],
        Operator::Sweep { pressure, .. } => [pressure.0, 0.0, 0.0, 0.0],
        Operator::Decant { fraction, .. }
        | Operator::Spill { fraction, .. }
        | Operator::RecoverSpill { fraction, .. }
        | Operator::Evaporate { fraction, .. } => [*fraction, 0.0, 0.0, 0.0],
        Operator::Impact { impulse_ns, .. } => [*impulse_ns, 0.0, 0.0, 0.0],
        Operator::Distil {
            fraction, energy, ..
        } => [
            fraction.unwrap_or(0.0),
            energy.map_or(0.0, |j| j.0),
            0.0,
            0.0,
        ],
        Operator::Extract { total_solvent, .. } => [total_solvent.0, 0.0, 0.0, 0.0],
        Operator::Wait { seconds } => [*seconds, 0.0, 0.0, 0.0],
        Operator::Electrolyse { amps, seconds, .. } => [*amps, *seconds, 0.0, 0.0],
        Operator::Grind { diameter_um, .. } => [*diameter_um, 0.0, 0.0, 0.0],
        Operator::Centrifuge {
            rpm,
            seconds,
            rotor_radius_m,
            counterbalance_g,
            ..
        } => [
            *rpm,
            *seconds,
            *rotor_radius_m,
            counterbalance_g.unwrap_or(0.0),
        ],
        Operator::Irradiate {
            wavelength_nm,
            irradiance_w_m2,
            ..
        } => [*wavelength_nm, *irradiance_w_m2, 0.0, 0.0],
        Operator::Dilute { volume, .. } => [volume.0, 0.0, 0.0, 0.0],
        Operator::SpikeNuclide { moles, .. } => [moles.0, 0.0, 0.0, 0.0],
        Operator::Titrate {
            concentration,
            step,
            target_ph,
            endpoint,
            ..
        } => [
            *concentration,
            step.0,
            *target_ph,
            match endpoint {
                Endpoint::Pe { value, .. } => *value,
                _ => 0.0,
            },
        ],
        Operator::Mix {
            fraction_a,
            fraction_b,
            ..
        } => [*fraction_a, *fraction_b, 0.0, 0.0],
        Operator::Transport { courant, .. } => [*courant, 0.0, 0.0, 0.0],
        Operator::TransferGas { fraction, .. } | Operator::WipeSurface { fraction, .. } => {
            [*fraction, 0.0, 0.0, 0.0]
        }
        Operator::SetClosure { .. }
        | Operator::NewVessel { .. }
        | Operator::RemoveVessel { .. }
        | Operator::Open { .. }
        | Operator::Discard { .. }
        | Operator::Filter { .. }
        | Operator::Ignite { .. }
        | Operator::Drain { .. }
        | Operator::Measure { .. }
        | Operator::Cell { .. }
        | Operator::Voltmeter { .. }
        | Operator::Smell { .. }
        | Operator::Taste { .. }
        | Operator::Feel { .. }
        | Operator::SkimFoam { .. }
        | Operator::DipInWater { .. }
        | Operator::BurnSpoon { .. }
        | Operator::Particles { .. }
        | Operator::TestGas { .. }
        | Operator::React { .. }
        | Operator::Magnet { .. } => [0.0; 4],
    };
    for number in numbers {
        finite(number, "operator quantity")?;
    }
    Ok(())
}

/// A share of what a vessel holds: `0.5`, or the same thing as `50%`.
fn parse_fraction(raw: &str) -> Result<f64, Refusal> {
    let bad = || {
        Refusal::new("error.bad-quantity", "bad {what} '{raw}'")
            .with("what", "fraction")
            .with("raw", raw)
    };
    match raw.strip_suffix('%') {
        Some(percent) => Ok(percent.parse::<f64>().map_err(|_| bad())? / 100.0),
        None => raw.parse().map_err(|_| bad()),
    }
}

pub fn parse_vessel(word: &str) -> Result<VesselId, Refusal> {
    let digits = word.trim_start_matches('v');
    let n: usize = digits.parse().map_err(|_| {
        Refusal::new("error.bad-vessel", "bad vessel '{word}' (use v1, v2, …)").with("word", word)
    })?;
    if n == 0 {
        return Err(Refusal::new(
            "error.vessels-start-at-one",
            "vessels are numbered from v1",
        ));
    }
    Ok(VesselId(n - 1))
}

/// [`parse_amount`] for a liquid poured at a stated temperature. A hot
/// millilitre holds less of it than a cold one; a gram is a gram.
fn parse_amount_at(word: &str, data: &SpeciesData, at: Option<Kelvin>) -> Result<Moles, Refusal> {
    let amount = parse_amount(word, data)?;
    let by_volume = matches!(
        split_unit(word)?.1,
        "mL" | "ml" | "L" | "l" | "cup" | "cups" | "splash" | "splashes" | "drop" | "drops"
    );
    Ok(match at {
        Some(t) if by_volume && data.standard_phase == species::Phase::Liquid => {
            Moles(amount.0 / crate::volumetrics::swelling(data.key, t.0))
        }
        _ => amount,
    })
}

/// `0.5mol`, `10g`, `100mL` (unit required, so units are never guessed).
pub fn parse_amount(word: &str, data: &SpeciesData) -> Result<Moles, Refusal> {
    let (value, unit) = split_unit(word)?;
    finite(value, "amount")?;
    let amount = match unit {
        "mol" => Ok(Moles(value)),
        // Household amounts. A child does not weigh things in grams, and
        // demanding they do is the fastest way to lose them. These are
        // ordinary kitchen measures, stated as such.
        "spoon" | "spoons" | "tsp" => Ok(data.moles_from_grams(Grams(value * 5.0))),
        "pinch" | "pinches" => Ok(data.moles_from_grams(Grams(value * 0.3))),
        "cup" | "cups" => Ok(data.moles_from_liters(Liters(value * 0.25))),
        "splash" | "splashes" => Ok(data.moles_from_liters(Liters(value * 0.02))),
        "drop" | "drops" => Ok(data.moles_from_liters(Liters(value * 0.00005))),
        "g" => Ok(data.moles_from_grams(Grams(value))),
        "mL" | "ml" => Ok(data.moles_from_liters(Liters(value / 1000.0))),
        "L" | "l" => Ok(data.moles_from_liters(Liters(value))),
        other => Err(Refusal::new(
            "error.unknown-amount",
            "unknown amount '{unit}' — try g, mL, L, mol, or a kitchen \
             measure: spoon, pinch, cup, splash, drop",
        )
        .with("unit", other)),
    }?;
    // A finite input can still overflow while converting a mass, volume or
    // kitchen measure to moles. Reject that at the grammar boundary too: every
    // operator containing an amount must remain serializable before it can
    // reach the bench or its saved log.
    finite(amount.0, "amount")?;
    Ok(amount)
}

/// Convert a user amount into a recipe's declared basis. Mass-fraction
/// materials may accept volume only when the reviewed recipe supplies a bulk
/// density; we never invent one at parse time.
pub fn parse_material_amount(word: &str, recipe: &MaterialRecipe) -> Result<f64, Refusal> {
    let (value, unit) = split_unit(word)?;
    if !value.is_finite() || value <= 0.0 {
        return Err(Refusal::new(
            "error.material-amount-positive",
            "material amount must be positive",
        ));
    }
    let amount = match recipe.basis {
        MaterialBasis::MassFraction => match unit {
            "g" => Ok(value),
            "mL" | "ml" => recipe
                .bulk_density
                .as_ref()
                .map(|density| value * density.value)
                .ok_or_else(|| {
                    Refusal::new(
                        "error.no-reviewed-bulk-density",
                        "material '{material}' has no reviewed bulk density; add it by mass (g)",
                    )
                    .with("material", &recipe.canonical_key)
                }),
            "L" | "l" => recipe
                .bulk_density
                .as_ref()
                .map(|density| value * 1000.0 * density.value)
                .ok_or_else(|| {
                    Refusal::new(
                        "error.no-reviewed-bulk-density",
                        "material '{material}' has no reviewed bulk density; add it by mass (g)",
                    )
                    .with("material", &recipe.canonical_key)
                }),
            other => Err(Refusal::new(
                "error.material-takes-mass-or-volume",
                "mass-fraction material '{material}' accepts g, mL, or L (got '{unit}')",
            )
            .with("material", &recipe.canonical_key)
            .with("unit", other)),
        },
        MaterialBasis::MoleFraction => match unit {
            "mol" => Ok(value),
            other => Err(Refusal::new(
                "error.material-takes-moles",
                "mole-fraction material '{material}' accepts mol (got '{unit}')",
            )
            .with("material", &recipe.canonical_key)
            .with("unit", other)),
        },
        MaterialBasis::VolumeFraction => match unit {
            "mL" | "ml" => Ok(value),
            "L" | "l" => Ok(value * 1000.0),
            other => Err(Refusal::new(
                "error.material-takes-volume",
                "volume-fraction material '{material}' accepts mL or L (got '{unit}')",
            )
            .with("material", &recipe.canonical_key)
            .with("unit", other)),
        },
    }?;
    finite(amount, "material amount")?;
    Ok(amount)
}

pub fn parse_energy(word: &str) -> Result<Joules, Refusal> {
    let (value, unit) = split_unit(word)?;
    let energy = match unit {
        "J" | "j" => Ok(Joules(value)),
        "kJ" | "kj" => Ok(Joules(value * 1000.0)),
        other => Err(Refusal::new(
            "error.unknown-energy-unit",
            "unknown energy unit '{unit}' (J, kJ)",
        )
        .with("unit", other)),
    }?;
    finite(energy.0, "energy")?;
    Ok(energy)
}

pub fn parse_volume(word: &str) -> Result<Liters, Refusal> {
    let (value, unit) = split_unit(word)?;
    if value <= 0.0 {
        return Err(Refusal::new(
            "error.headspace-volume-positive",
            "headspace volume must be positive",
        ));
    }
    let volume = match unit {
        "mL" | "ml" => Ok(Liters(value / 1000.0)),
        "L" | "l" => Ok(Liters(value)),
        other => Err(Refusal::new(
            "error.unknown-volume-unit",
            "unknown volume unit '{unit}' (mL, L)",
        )
        .with("unit", other)),
    }?;
    finite(volume.0, "volume")?;
    Ok(volume)
}

pub fn parse_pressure(word: &str) -> Result<Pascal, Refusal> {
    let (value, unit) = split_unit(word)?;
    if value <= 0.0 {
        return Err(Refusal::new(
            "error.pressure-positive",
            "pressure must be positive",
        ));
    }
    let pressure = match unit {
        "Pa" | "pa" => Ok(Pascal(value)),
        "kPa" | "kpa" => Ok(Pascal(value * 1_000.0)),
        "bar" => Ok(Pascal(value * 100_000.0)),
        "atm" => Ok(Pascal(value * Pascal::ATMOSPHERIC.0)),
        other => Err(Refusal::new(
            "error.unknown-pressure-unit",
            "unknown pressure unit '{unit}' (Pa, kPa, bar, atm)",
        )
        .with("unit", other)),
    }?;
    finite(pressure.0, "pressure")?;
    Ok(pressure)
}

/// Optional trailing `@ 60C` / `@ 333K` on `add`.
pub fn parse_at(words: &[&str]) -> Result<Option<Kelvin>, Refusal> {
    let temperature = match words {
        [] => Ok(None),
        ["@", t] => {
            let (value, unit) = split_unit(t)?;
            match unit {
                "C" | "c" => Ok(Some(Kelvin::from_celsius(value))),
                "K" | "k" => Ok(Some(Kelvin(value))),
                other => Err(Refusal::new(
                    "error.unknown-temperature-unit",
                    "unknown temperature unit '{unit}' (C, K)",
                )
                .with("unit", other)),
            }
        }
        _ => Err(Refusal::new(
            "error.temperature-goes-last",
            "temperature goes last: … @ 60C",
        )),
    }?;
    if let Some(value) = temperature {
        finite(value.0, "temperature")?;
    }
    Ok(temperature)
}

fn parse_duration_seconds(raw: &str) -> Result<f64, Refusal> {
    parse_suffixed(
        raw,
        &[
            ("", 1.0),
            ("s", 1.0),
            ("sec", 1.0),
            ("secs", 1.0),
            ("seconds", 1.0),
            ("min", 60.0),
            ("mins", 60.0),
            ("minutes", 60.0),
            ("h", 3600.0),
            ("hr", 3600.0),
            ("hours", 3600.0),
        ],
        "duration",
    )
}

fn split_unit(word: &str) -> Result<(f64, &str), Refusal> {
    // Do not split at the `e` in scientific notation. Looking for the first
    // alphabetic byte made a perfectly ordinary generated dose such as
    // `8e-05mol` become the number `8` with the unit `e-05mol`.
    for (split, _) in word.char_indices().skip(1) {
        let (number, unit) = word.split_at(split);
        if unit.chars().all(|c| c.is_ascii_alphabetic()) {
            if let Ok(value) = number.parse::<f64>() {
                return Ok((value, unit));
            }
        }
    }
    Err(Refusal::new(
        "error.needs-number-and-unit",
        "'{word}' needs a valid number and unit suffix",
    )
    .with("word", word))
}

/// A number with a unit suffix, matched longest-first so `ms` cannot be
/// read as `m`. Shared by the operators that take a physical quantity.
fn parse_suffixed(raw: &str, units: &[(&str, f64)], what: &str) -> Result<f64, Refusal> {
    let digits: String = raw
        .chars()
        .take_while(|c| c.is_ascii_digit() || *c == '.')
        .collect();
    let value: f64 = digits.parse().map_err(|_| {
        Refusal::new("error.bad-quantity", "bad {what} '{raw}'")
            .with("what", what)
            .with("raw", raw)
    })?;
    let suffix = raw[digits.len()..].trim().to_ascii_lowercase();
    let mut best: Option<f64> = None;
    for (name, scale) in units {
        if suffix == *name {
            best = Some(*scale);
            break;
        }
    }
    match best {
        Some(scale) if value > 0.0 => Ok(value * scale),
        Some(_) => Err(
            Refusal::new("error.quantity-positive", "{what} must be positive").with("what", what),
        ),
        None => Err(Refusal::new(
            "error.unknown-quantity-unit",
            "unknown {what} unit '{unit}'",
        )
        .with("what", what)
        .with("unit", suffix)),
    }
}

#[cfg(test)]
mod tests;
