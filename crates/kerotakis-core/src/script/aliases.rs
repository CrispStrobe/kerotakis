//! Canonical verb/word inventories and per-locale alias rewrite tables for `.lab` scripts.

use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

use crate::i18n::Locale;
use crate::material;
use crate::ops::Instrument;
use crate::species;
use crate::vessel::VESSEL_KINDS;

/// Parse one bench command into an operator. Meta commands (register,
/// inspect) return `None` — they are session state, not bench state.
/// The grammar's public inventory: every verb `parse_op` accepts, with a
/// canonical example line (GUI-029). A UI's affordance manifest is checked
/// against this list by the protocol conformance suite, and the test at
/// the bottom of this file keeps each example honest against the parser.
/// Aliases share their canonical verb's row.
pub const VERBS: &[(&str, &str)] = &[
    ("new", "new"),
    ("remove", "remove v1"),
    ("discard", "discard v1"),
    ("add", "add v1 water 100mL"),
    ("stock", "stock NaCl 0.5mol"),
    ("heat", "heat v1 10kJ"),
    ("cool", "cool v1 10kJ"),
    ("wall", "wall v1 auto"),
    ("wait", "wait 30s"),
    ("ignite", "ignite v1"),
    ("stir", "stir v1 500rpm 10s"),
    ("seal", "seal v1 500mL"),
    ("stopper", "stopper v1"),
    ("plug", "plug v1 cotton"),
    ("collect_gas", "collect_gas v1 v2"),
    ("pour_gas", "pour_gas v1 v2 0.5"),
    ("regulate", "regulate v1 1.5bar 500mL"),
    ("sweep", "sweep v1 1bar"),
    ("open", "open v1"),
    ("filter", "filter v1 v2"),
    ("evaporate", "evaporate v1 0.5"),
    ("decant", "decant v1 v2 0.5"),
    ("drain", "drain v1 v2"),
    ("extract", "extract v1 v2 hexane 0.5mol stages 4"),
    ("distil", "distil v1 v2 0.5"),
    ("measure", "measure v1 ph"),
    ("chromatograph", "chromatograph v1"),
    ("electrolyse", "electrolyse v1 0.5A 30min"),
    ("cell", "cell v1 v2"),
    ("grind", "grind v1 NaCl 50um"),
    ("centrifuge", "centrifuge v1 3000rpm 60s 8cm 100g"),
    ("irradiate", "irradiate v1 254nm 10W/m2"),
    ("dilute", "dilute v1 100mL"),
    ("titrate", "titrate v1 NaOH 1M 1mL until ph 7"),
    ("magnet", "magnet v1 v2"),
    ("transport", "transport v1 v2 v3 from v4 to v5 steps 3"),
    ("react", "react v1 esterification"),
    ("test", "test v1 pop"),
    ("particles", "particles v1"),
    ("smell", "smell v1"),
    ("taste", "taste v1"),
    ("feel", "feel v1"),
    ("skim", "skim v1"),
    ("wipe", "wipe v1 v2 1.0"),
    ("dip", "dip v1 v2"),
    ("burn_spoon", "burn_spoon v1"),
];

/// The verbs the parser accepts that `VERBS` does not list, because the
/// inventory keeps one row per idea and each of these is a second word
/// for a row that is already there — `look` for the eyes, `mix` for a
/// two-vessel pour, `voltmeter` for touching two half-cells together.
///
/// A whole verb to the person typing it, so each needs its own word in
/// every language: `i18n_coverage` gates them beside `VERBS`.
pub const VERB_SYNONYMS: &[&str] = &[
    "look",
    "observe",
    "waft",
    "zoom",
    "mix",
    "voltmeter",
    // `pour v2 v1` is `decant v2 v1 1`: the word a learner reaches for when
    // two prepared solutions are combined (sweep D, G-D9, 2026-12-02).
    "pour",
];

/// The same word, spelt the other way. Nothing to translate — a language
/// that is not English has one spelling of its own word — so these are
/// kept apart from the synonyms above and gated by neither.
pub const VERB_SPELLINGS: &[&str] = &["distill", "electrolyze"];

/// The words that ask the SHELL something rather than the bench. They
/// never become operators, and they are English words this grammar
/// already spends, so no alias may claim one.
pub const SESSION_WORDS: &[&str] = &[
    "register",
    "inspect",
    "explain",
    "species",
    "help",
    "structure",
    "identify",
    "coverage",
];

/// Every word `measure` accepts, and the instrument it names.
///
/// A table rather than a match arm because two other things now have to
/// read it: the alias layer, which may not hand a language a word this
/// list already spends, and the test that walks it. A match arm is
/// readable and unenumerable, and the second property is the expensive
/// one.
pub const INSTRUMENT_WORDS: &[(&str, Instrument)] = &[
    ("thermometer", Instrument::Thermometer),
    ("temp", Instrument::Thermometer),
    ("balance", Instrument::Balance),
    ("mass", Instrument::Balance),
    ("ph", Instrument::PhMeter),
    ("phmeter", Instrument::PhMeter),
    ("eyes", Instrument::Eyes),
    ("look", Instrument::Eyes),
    ("pressure", Instrument::PressureGauge),
    ("gauge", Instrument::PressureGauge),
    ("volume", Instrument::VolumeMeter),
    ("conductivity", Instrument::ConductivityMeter),
    ("density", Instrument::Densitometer),
    ("hydrometer", Instrument::Densitometer),
    ("densitometer", Instrument::Densitometer),
    ("spectrophotometer", Instrument::Spectrophotometer),
    ("uvvis", Instrument::Spectrophotometer),
    ("calorimeter", Instrument::Calorimeter),
    ("chromatograph", Instrument::Chromatograph),
    ("column", Instrument::Chromatograph),
    ("geiger", Instrument::GeigerCounter),
    // EXP-33. Both spellings, because a learner types the quantity and a
    // technician types the apparatus.
    ("melting_point", Instrument::MeltingPointApparatus),
    ("melting-point", Instrument::MeltingPointApparatus),
    ("mp", Instrument::MeltingPointApparatus),
    ("boiling_point", Instrument::BoilingPointApparatus),
    ("boiling-point", Instrument::BoilingPointApparatus),
    ("bp", Instrument::BoilingPointApparatus),
];

/// The instrument a word names, or nothing.
pub fn instrument_by_word(word: &str) -> Option<Instrument> {
    INSTRUMENT_WORDS
        .iter()
        .find(|(name, _)| *name == word)
        .map(|(_, instrument)| *instrument)
}

/// The classical gas tests `test <vessel> <name>` runs. Kept beside the
/// match that reads them so the alias layer can see the English.
pub const GAS_TEST_WORDS: &[&str] = &["pop", "splint", "limewater", "litmus", "blue_litmus"];

/// The flames `heat … on <source>` accepts, as `HeatSource::by_name`
/// spells them.
pub const HEAT_SOURCE_WORDS: &[&str] = &[
    "burner",
    "bunsen",
    "bunsenburner",
    "bunsen-burner",
    "hotplate",
    "hot-plate",
    "plate",
    "candle",
];

/// The small words that hold a command together and mean nothing on
/// their own.
pub const GRAMMAR_WORDS: &[&str] = &[
    "until",
    "into",
    "from",
    "to",
    "steps",
    "courant",
    "drain",
    "reservoir",
    "max",
    "stages",
    "persists",
    "disappears",
    "colour",
    "color",
    "ph",
    "pe",
    "above",
    "below",
    "on",
    "with",
    "positive",
    "negative",
    "@",
];

/// Is this word already a verb of the English grammar?
pub fn is_canonical_verb(word: &str) -> bool {
    let word = word.to_ascii_lowercase();
    let word = word.as_str();
    VERBS.iter().any(|(verb, _)| *verb == word)
        || VERB_SYNONYMS.contains(&word)
        || VERB_SPELLINGS.contains(&word)
        || SESSION_WORDS.contains(&word)
}

/// Is this word already spent somewhere else in the English grammar —
/// an instrument, a gas test, a flame, a glassware kind, a joining word,
/// or the key of a species on the shelf?
///
/// Species keys are compared in lower case on purpose. `PE` is
/// polyethylene and `pe` is the redox endpoint; a language that wanted
/// `pe` for something of its own would collide with both, and the point
/// of this check is to catch exactly that before it reaches a learner.
pub(crate) fn is_canonical_word(word: &str) -> bool {
    let lower = word.to_ascii_lowercase();
    let lower = lower.as_str();
    INSTRUMENT_WORDS.iter().any(|(name, _)| *name == lower)
        || GAS_TEST_WORDS.contains(&lower)
        || HEAT_SOURCE_WORDS.contains(&lower)
        || GRAMMAR_WORDS.contains(&lower)
        || VESSEL_KINDS.iter().any(|(kind, _)| *kind == lower)
        || crate::foam::flask_summary(lower).is_some()
        || is_canonical_verb(lower)
        || species::registry()
            .iter()
            .any(|data| data.key.eq_ignore_ascii_case(lower))
}

// ── The alias layer (I18N) ──────────────────────────────────────────
//
// The canonical script is English and stays English: a lesson, a saved
// session, the operator log, the corpus and the replay cache all carry
// English lines, so a session typed in German replays byte-identically
// on a machine that has never heard of German. What a language gets is
// an alias layer READ AT PARSE TIME and rewritten away before anything
// is stored.
//
// Every alias is data. `crates/kerotakis-core/i18n/<code>.toml` carries
// `[script-verb]`, `[script-instrument]`, `[script-test]`,
// `[script-source]` and `[script-word]`, keyed by the canonical token
// with a comma-separated list of that language's words for it; species
// come from `[species]` read backwards and glassware from `[glassware]`.
// Adding French is adding `fr.toml`. There is no German in this file,
// and there must not be — a match arm here is a language the next
// translator cannot add without a Rust change.

/// One language's rewrite tables: the first word, and every word after
/// it.
#[derive(Default)]
pub(super) struct AliasIndex {
    pub(super) verbs: HashMap<String, String>,
    pub(super) words: HashMap<String, String>,
    /// The other direction, for the words a UI OFFERS rather than the
    /// words it accepts: canonical verb → the first alias its translator
    /// listed, and canonical substance or glassware → its name in this
    /// language. Only those two: a hint is worth having because it is a
    /// line the learner could have typed, and `until pe > 8` stays
    /// itself in every language.
    pub(super) verb_display: HashMap<String, String>,
    pub(super) word_display: HashMap<String, String>,
    /// How many words the longest NAME in this language is made of.
    ///
    /// Read off the table as it is built rather than guessed. I guessed
    /// five and French has `eau de Javel (hypochlorite de sodium)`,
    /// which is six — so the rewriter stopped one word short of a name
    /// the catalogue holds, and only that one name failed, which is the
    /// worst way for a bound to be wrong. A language whose names are
    /// longer than any shipped today costs nothing here.
    pub(super) longest_name_in_words: usize,
}

/// Claim `alias` for `canonical`, honouring the two rules.
///
/// English wins: a word this grammar already spends is never taken over
/// by a translation of something else. And an alias claimed twice is
/// dropped rather than resolved, because the alternative is a bench that
/// does one of two things depending on which section was read first.
/// Whether this table may hold an alias made of several words.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Phrases {
    Yes,
    No,
}

pub(super) fn claim(
    map: &mut HashMap<String, String>,
    dropped: &mut HashSet<String>,
    alias: &str,
    canonical: &str,
    already_english: impl Fn(&str) -> bool,
    phrases: Phrases,
    widest: &mut usize,
) {
    let alias = alias.trim().to_lowercase();
    // A NAME may be several words; a VERB may not.
    //
    // This rejected every alias with a space in it, which is why
    // `chlorure de sodium` and `eau de chaux` were not merely unmatched
    // but absent: the catalogue offered them and the index threw them
    // away. The rule was right while the rewriter walked one token at a
    // time — a phrase it could never look up is dead weight — and it is
    // what made German look complete, because German compounds and had
    // no phrases to lose.
    //
    // Verbs keep the old rule. They are matched at position 0 only, one
    // token, and an alias the matcher cannot reach is still dead weight.
    if alias.is_empty() || dropped.contains(&alias) {
        return;
    }
    if phrases == Phrases::No && alias.contains(char::is_whitespace) {
        return;
    }
    let words = alias.split_whitespace().count();
    if already_english(&alias) {
        return;
    }
    if phrases == Phrases::Yes && words > *widest {
        *widest = words;
    }
    match map.get(&alias).cloned() {
        Some(existing) if existing.as_str() != canonical => {
            map.remove(&alias);
            dropped.insert(alias);
        }
        Some(_) => {}
        None => {
            map.insert(alias, canonical.to_string());
        }
    }
}

pub(super) fn split_aliases(list: &str) -> impl Iterator<Item = &str> {
    list.split(',').map(str::trim).filter(|a| !a.is_empty())
}

fn build_alias_index(locale: Locale) -> AliasIndex {
    let mut index = AliasIndex::default();
    let mut dropped_verbs = HashSet::new();
    let mut dropped_words = HashSet::new();
    let mut widest = 1usize;
    // Every (canonical, alias) pair in the order the catalogue lists it,
    // so the display pass below can take the FIRST alias that survived —
    // the one the translator put first — without depending on a map's
    // iteration order.
    let mut verb_order: Vec<(String, String)> = Vec::new();
    let mut name_order: Vec<(String, String)> = Vec::new();

    for (canonical, list) in locale.section("script-verb") {
        debug_assert!(
            is_canonical_verb(canonical),
            "i18n/{}.toml [script-verb] names '{canonical}', which is no verb of this grammar",
            locale.code()
        );
        if !is_canonical_verb(canonical) {
            continue;
        }
        for alias in split_aliases(list) {
            claim(
                &mut index.verbs,
                &mut dropped_verbs,
                alias,
                canonical,
                is_canonical_verb,
                Phrases::No,
                &mut widest,
            );
            verb_order.push((canonical.to_string(), alias.to_string()));
        }
    }

    for section in [
        "script-instrument",
        "script-test",
        "script-source",
        "script-word",
    ] {
        for (canonical, list) in locale.section(section) {
            debug_assert!(
                is_canonical_word(canonical),
                "i18n/{}.toml [{section}] names '{canonical}', which this grammar never accepts",
                locale.code()
            );
            for alias in split_aliases(list) {
                claim(
                    &mut index.words,
                    &mut dropped_words,
                    alias,
                    canonical,
                    is_canonical_word,
                    Phrases::Yes,
                    &mut widest,
                );
            }
        }
    }

    // Glassware and species need no table of their own: the catalogue
    // already carries both, for the sentences the bench writes. Read
    // backwards they are the words a learner may type — which is the
    // whole reason a translator should never have to write a name twice.
    for (kind, _) in VESSEL_KINDS {
        if let Some(name) = locale.lookup(&format!("glassware.{kind}")) {
            claim(
                &mut index.words,
                &mut dropped_words,
                name,
                kind,
                is_canonical_word,
                Phrases::Yes,
                &mut widest,
            );
            name_order.push(((*kind).to_string(), name.to_string()));
        }
    }
    for data in species::registry() {
        let Some(name) = locale.lookup(&format!("species.{}", data.name)) else {
            continue;
        };
        // The shelf has two halves and German sometimes has one word for
        // both: `Ammoniumnitrat` is the pure substance `NH4NO3` and also
        // the bottle `ammonium_nitrate`, which English tells apart by
        // spelling them differently. Rule 1 applies across the halves as
        // well — the word is left alone, and the bottle answers it the
        // way it always has.
        if material::lookup(name, None).is_some() {
            dropped_words.insert(name.to_lowercase());
            index.words.remove(&name.to_lowercase());
            continue;
        }
        claim(
            &mut index.words,
            &mut dropped_words,
            name,
            data.key,
            is_canonical_word,
            Phrases::Yes,
            &mut widest,
        );
        name_order.push((data.key.to_string(), name.to_string()));
    }

    // The display pass: the first alias that actually survived, which is
    // never a word that was dropped for colliding with English or with
    // another canonical token. A hint the parser would refuse is worse
    // than no hint.
    for (canonical, alias) in verb_order {
        if index.verbs.get(&alias.to_lowercase()) == Some(&canonical) {
            index.verb_display.entry(canonical).or_insert(alias);
        }
    }
    for (canonical, name) in name_order {
        if index.words.get(&name.to_lowercase()) == Some(&canonical) {
            index.word_display.entry(canonical).or_insert(name);
        }
    }
    index.longest_name_in_words = widest;
    index
}

/// The rewrite tables for one language, built once.
pub(super) fn alias_index(locale: Locale) -> &'static AliasIndex {
    static INDEXES: OnceLock<HashMap<&'static str, AliasIndex>> = OnceLock::new();
    static EMPTY: OnceLock<AliasIndex> = OnceLock::new();
    INDEXES
        .get_or_init(|| {
            Locale::available()
                .into_iter()
                .filter(|locale| !locale.is_english())
                .map(|locale| (locale.code(), build_alias_index(locale)))
                .collect()
        })
        .get(locale.code())
        .unwrap_or_else(|| EMPTY.get_or_init(AliasIndex::default))
}

/// Rewrite a command line from `locale` into the canonical English
/// grammar, or `None` when it already is canonical.
///
/// Word by word, and never over a word the English grammar itself
/// spends: a line that parses in English parses to exactly the same
/// operator in every language, which is what keeps the shipped lessons
/// and the replay cache out of this entirely.
///
/// Materials are looked up rather than tabulated. `material::lookup`
/// already matches a recipe's `aliases.<lang>` in any language — it is
/// how `add v1 Milch 100mL` has always worked — so the only thing
/// missing was the rewrite back to `whole_milk` for the log, and a pack
/// loaded at runtime gets it for free.
pub fn canonical_line_in(line: &str, locale: Locale) -> Option<String> {
    if locale.is_english() {
        return None;
    }
    let trimmed = line.trim();
    if trimmed.is_empty() || trimmed.starts_with('#') {
        return None;
    }
    let index = alias_index(locale);
    let mut changed = false;
    let mut out: Vec<String> = Vec::new();
    let words: Vec<&str> = trimmed.split_whitespace().collect();
    let mut position = 0;
    while position < words.len() {
        let word = words[position];
        // A NAME IS NOT A WORD. This walked one token at a time, so every
        // name that is a phrase was invisible to it: the catalogue holds
        // `chlorure de sodium -> NaCl` and `eau de chaux -> limewater`
        // and the lookup asked it about `chlorure` and `eau`. German
        // compounds — `Natriumchlorid` is one token — so German never
        // showed the hole, and French, which builds its chemical names
        // out of `de`, hides almost all of its 193 species names behind
        // it. The shelf shows a name the parser then refuses, which is
        // the same defect the material aliases had one layer up.
        //
        // Longest span first, so `eau de chaux` is the limewater test
        // rather than water followed by two words nobody claimed.
        if position > 0 {
            let reach = index.longest_name_in_words.min(words.len() - position);
            let mut claimed = None;
            for take in (2..=reach).rev() {
                let phrase = words[position..position + take].join(" ");
                let lower = phrase.to_lowercase();
                if let Some(canonical) = index.words.get(&lower) {
                    claimed = Some((take, canonical.clone()));
                    break;
                }
                if let Some(recipe) = material::lookup(&phrase, None)
                    .filter(|recipe| !recipe.matches(&phrase, Some("en")))
                {
                    claimed = Some((take, recipe.canonical_key));
                    break;
                }
            }
            if let Some((take, canonical)) = claimed {
                changed = true;
                out.push(canonical);
                position += take;
                continue;
            }
        }
        let lower = word.to_lowercase();
        let canonical = if position == 0 {
            if is_canonical_verb(word) {
                None
            } else {
                index.verbs.get(&lower).cloned()
            }
        } else if is_canonical_word(word) || species::lookup_key(word).is_some() {
            None
        } else {
            index.words.get(&lower).cloned().or_else(|| {
                // Not a number, not a vessel: those are most of a line and
                // none of them is ever a bottle on the shelf.
                if word.starts_with(|c: char| c.is_ascii_digit()) {
                    return None;
                }
                material::lookup(word, None)
                    // A bottle the English grammar can already name keeps
                    // the name that was typed. Rewriting `milk` to
                    // `whole_milk` because a German is at the keyboard
                    // would make one lesson two scripts, and the point of
                    // this layer is that it makes none.
                    .filter(|recipe| !recipe.matches(word, Some("en")))
                    .map(|recipe| recipe.canonical_key)
            })
        };
        match canonical {
            Some(canonical) => {
                changed = true;
                out.push(canonical);
            }
            None => out.push(word.to_string()),
        }
        position += 1;
    }
    changed.then(|| out.join(" "))
}

/// A canonical example line as a learner of `locale` may type it, or
/// `None` when it is already the line they would write.
///
/// The inverse of [`canonical_line_in`], and only for what a UI OFFERS —
/// the command bar's hints and its placeholder. The verb and the
/// substance names change; the numbers, the units and the joining words
/// do not, because those are the same in every language this grammar has
/// and because a hint must be a line the parser takes. That last is a
/// test, not a hope: every hint is fed back through `canonical_line_in`
/// and must come out as the example it was made from.
pub fn example_in(line: &str, locale: Locale) -> Option<String> {
    if locale.is_english() {
        return None;
    }
    let index = alias_index(locale);
    let mut changed = false;
    let mut out: Vec<String> = Vec::new();
    for (position, word) in line.split_whitespace().enumerate() {
        let display = if position == 0 {
            index.verb_display.get(word)
        } else {
            index.word_display.get(word)
        };
        match display {
            Some(display) => {
                changed = true;
                out.push(display.clone());
            }
            None => out.push(word.to_string()),
        }
    }
    changed.then(|| out.join(" "))
}
