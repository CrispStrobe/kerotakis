//! The gate for the sentences the engine BUILDS (I18N-7, I18N-8).
//!
//! `tests/i18n_coverage.rs` walks the registries and asks whether German
//! has a word for each TERM the engine can put on a screen. It says so
//! itself, in the list of what it consciously does not cover:
//!
//! > **`appearance::observe`'s composed sentence.** `Appearance.words` is
//! > prose assembled in `appearance.rs`, not a term drawn from a table.
//! > It needs call-site keys before any catalogue can reach it.
//!
//! It has them now, and this is that gate. Two halves, because a composed
//! sentence can be untranslated in two different ways and only one of
//! them is visible from the source:
//!
//! 1. **Static.** Every `Phrase::new`/`Phrase::bare` key written anywhere
//!    in the engine must exist in every shipped catalogue, and the
//!    translation's holes must match the source's. The denominator is
//!    read out of the Rust, not maintained by hand — a list of keys to
//!    check is a list someone forgets to extend on the commit that needed
//!    it, which is exactly how #505 reported `models.toml` at 100% German
//!    with 325 of 409 strings in English.
//! 2. **Dynamic.** A real beaker is observed and the clause tree it
//!    produces is walked: every key AND every term slot in it must
//!    resolve in German. This is the half that catches a sentence the
//!    source spells correctly and the catalogue answers in English —
//!    a colour word nobody translated, a species with no German name.
//!
//! Adding French makes both halves fail until `fr.toml` carries the rows,
//! which is the intended behaviour: the gate is over `Locale::available`,
//! so a new language is checked the moment it is registered.

use std::collections::BTreeSet;

use kerotakis_core::phrase::{Phrase, Slot};
use kerotakis_core::species::Phase;
use kerotakis_core::{appearance, scene, Locale, Moles, SpeciesId, Vessel, VesselId};

/// Every file that composes a sentence out of `Phrase`.
///
/// Source text rather than a registry, because a `Phrase` is written at a
/// call site and there is no table to walk. Adding a file here is the one
/// piece of bookkeeping this gate needs; forgetting to costs coverage,
/// never correctness, and `unknown_composers_are_declared` below fails if
/// a new file starts composing without being listed.
const COMPOSERS: &[(&str, &str)] = &[
    ("chlorine.rs", include_str!("../src/chlorine.rs")),
    (
        "nitrogen_oxides.rs",
        include_str!("../src/nitrogen_oxides.rs"),
    ),
    ("haloform.rs", include_str!("../src/haloform.rs")),
    ("layers.rs", include_str!("../src/layers.rs")),
    ("hmix.rs", include_str!("../src/hmix.rs")),
    ("dry_reactions.rs", include_str!("../src/dry_reactions.rs")),
    (
        "nitrate_decomposition.rs",
        include_str!("../src/nitrate_decomposition.rs"),
    ),
    (
        "sulfide_synthesis.rs",
        include_str!("../src/sulfide_synthesis.rs"),
    ),
    ("permanganate.rs", include_str!("../src/permanganate.rs")),
    (
        "potential_redox.rs",
        include_str!("../src/potential_redox.rs"),
    ),
    (
        "carbonate_endpoint.rs",
        include_str!("../src/carbonate_endpoint.rs"),
    ),
    (
        "kerotakis-phreeqc/inventory.rs",
        include_str!("../../kerotakis-phreeqc/src/inventory.rs"),
    ),
    ("orchestrator.rs", include_str!("../src/orchestrator.rs")),
    ("flame.rs", include_str!("../src/flame.rs")),
    ("dryness.rs", include_str!("../src/dryness.rs")),
    (
        "starch_amylase.rs",
        include_str!("../src/starch_amylase.rs"),
    ),
    (
        "kerotakis-phreeqc/aqueous.rs",
        include_str!("../../kerotakis-phreeqc/src/aqueous.rs"),
    ),
    (
        "kerotakis-phreeqc/pass.rs",
        include_str!("../../kerotakis-phreeqc/src/aqueous/pass.rs"),
    ),
    (
        "kerotakis-phreeqc/setup.rs",
        include_str!("../../kerotakis-phreeqc/src/aqueous/setup.rs"),
    ),
    (
        "kerotakis-phreeqc/readback.rs",
        include_str!("../../kerotakis-phreeqc/src/aqueous/readback.rs"),
    ),
    (
        "kerotakis-phreeqc/rebuild.rs",
        include_str!("../../kerotakis-phreeqc/src/aqueous/rebuild.rs"),
    ),
    (
        "kerotakis-phreeqc/closure.rs",
        include_str!("../../kerotakis-phreeqc/src/aqueous/closure.rs"),
    ),
    (
        "kerotakis-phreeqc/crystal.rs",
        include_str!("../../kerotakis-phreeqc/src/aqueous/crystal.rs"),
    ),
    (
        "kerotakis-phreeqc/input.rs",
        include_str!("../../kerotakis-phreeqc/src/aqueous/input.rs"),
    ),
    (
        "kerotakis-phreeqc/partition.rs",
        include_str!("../../kerotakis-phreeqc/src/aqueous/partition.rs"),
    ),
    (
        "kerotakis-phreeqc/projection.rs",
        include_str!("../../kerotakis-phreeqc/src/aqueous/projection.rs"),
    ),
    (
        "kerotakis-phreeqc/characterize.rs",
        include_str!("../../kerotakis-phreeqc/src/aqueous/characterize.rs"),
    ),
    (
        "kerotakis-phreeqc/routing.rs",
        include_str!("../../kerotakis-phreeqc/src/aqueous/routing.rs"),
    ),
    (
        "kerotakis-phreeqc/activity_range.rs",
        include_str!("../../kerotakis-phreeqc/src/activity_range.rs"),
    ),
    (
        "kerotakis-phreeqc/phase_diagnostics.rs",
        include_str!("../../kerotakis-phreeqc/src/phase_diagnostics.rs"),
    ),
    (
        "kerotakis-phreeqc/dbindex.rs",
        include_str!("../../kerotakis-phreeqc/src/dbindex.rs"),
    ),
    (
        "kerotakis-cea/thermal.rs",
        include_str!("../../kerotakis-cea/src/thermal.rs"),
    ),
    (
        "kerotakis-org/family_oracle.rs",
        include_str!("../../kerotakis-org/src/family_oracle.rs"),
    ),
    ("acid_endpoint.rs", include_str!("../src/acid_endpoint.rs")),
    ("appearance.rs", include_str!("../src/appearance.rs")),
    ("biuret.rs", include_str!("../src/biuret.rs")),
    (
        "complex_optics.rs",
        include_str!("../src/complex_optics.rs"),
    ),
    (
        "reducing_sugar.rs",
        include_str!("../src/reducing_sugar.rs"),
    ),
    (
        "concentrated_sulfuric.rs",
        include_str!("../src/concentrated_sulfuric.rs"),
    ),
    (
        "aqueous_continuation.rs",
        include_str!("../src/aqueous_continuation.rs"),
    ),
    ("amphoteric.rs", include_str!("../src/amphoteric.rs")),
    ("displacement.rs", include_str!("../src/displacement.rs")),
    ("solve.rs", include_str!("../src/solve.rs")),
    ("state.rs", include_str!("../src/solve/state.rs")),
    ("phase.rs", include_str!("../src/solve/phase.rs")),
    ("honesty.rs", include_str!("../src/solve/honesty.rs")),
    ("nonaqueous.rs", include_str!("../src/nonaqueous.rs")),
    ("render.rs", include_str!("../src/render.rs")),
    (
        "render/supplies.rs",
        include_str!("../src/render/supplies.rs"),
    ),
    (
        "render/materials.rs",
        include_str!("../src/render/materials.rs"),
    ),
    (
        "render/temperature.rs",
        include_str!("../src/render/temperature.rs"),
    ),
    (
        "render/apparatus.rs",
        include_str!("../src/render/apparatus.rs"),
    ),
    (
        "render/observations.rs",
        include_str!("../src/render/observations.rs"),
    ),
    (
        "render/separations.rs",
        include_str!("../src/render/separations.rs"),
    ),
    (
        "render/reactions.rs",
        include_str!("../src/render/reactions.rs"),
    ),
    (
        "render/combustion.rs",
        include_str!("../src/render/combustion.rs"),
    ),
    (
        "render/solution.rs",
        include_str!("../src/render/solution.rs"),
    ),
    (
        "render/instruments.rs",
        include_str!("../src/render/instruments.rs"),
    ),
    ("render/gas.rs", include_str!("../src/render/gas.rs")),
    ("halogen_redox.rs", include_str!("../src/halogen_redox.rs")),
    // I18N-11. The scene's own sentences, which reach the reader without
    // passing through `render.rs`: the web bench paints its caption and
    // its accessibility text from the scene object.
    ("scene.rs", include_str!("../src/scene.rs")),
    // I18N-10, tranche by tranche: a file joins this list on the commit
    // that gives its first `Event::NotYetModeled` a `reason`.
    ("selectivity.rs", include_str!("../src/selectivity.rs")),
    ("gas_tests.rs", include_str!("../src/gas_tests.rs")),
    ("clock.rs", include_str!("../src/clock.rs")),
    ("family.rs", include_str!("../src/family.rs")),
    ("bench.rs", include_str!("../src/bench.rs")),
    ("cool.rs", include_str!("../src/bench/cool.rs")),
    (
        "electrolyse.rs",
        include_str!("../src/bench/electrolyse.rs"),
    ),
    ("extract.rs", include_str!("../src/bench/extract.rs")),
    ("gas.rs", include_str!("../src/bench/gas.rs")),
    ("measure.rs", include_str!("../src/bench/measure.rs")),
    ("react.rs", include_str!("../src/bench/react.rs")),
    ("separation.rs", include_str!("../src/bench/separation.rs")),
    ("titrate.rs", include_str!("../src/bench/titrate.rs")),
    // I18N-12. Corrosion composed four verdicts and three clauses as
    // finished `format!`s until a French transcript printed "nothing
    // rusts in this vessel" in the middle of French prose.
    ("corrosion.rs", include_str!("../src/corrosion.rs")),
    // I18N-10's tail. Each one composes a refusal a SOLVER passes
    // through: the solvent-activity range, the still's missing
    // properties, the proton-consuming rate step.
    ("states.rs", include_str!("../src/states.rs")),
    ("volatility.rs", include_str!("../src/volatility.rs")),
    ("kinetics.rs", include_str!("../src/kinetics.rs")),
    ("locality.rs", include_str!("../src/locality.rs")),
    (
        "apparatus_geometry.rs",
        include_str!("../src/apparatus_geometry.rs"),
    ),
    ("paper.rs", include_str!("../src/paper.rs")),
    ("kit_apparatus.rs", include_str!("../src/kit_apparatus.rs")),
    ("electrochem.rs", include_str!("../src/electrochem.rs")),
    ("food.rs", include_str!("../src/food.rs")),
    (
        "surface_tension.rs",
        include_str!("../src/surface_tension.rs"),
    ),
    (
        "chemiluminescence.rs",
        include_str!("../src/chemiluminescence.rs"),
    ),
    ("biopolymer.rs", include_str!("../src/biopolymer.rs")),
    (
        "thermal_chemistry.rs",
        include_str!("../src/thermal_chemistry.rs"),
    ),
    // `Provenance.routing` — why one engine answered and not another.
    // Not a refusal: this one is said BESIDE the numbers rather than
    // instead of them, and it was the third place a solver welded a
    // finished English paragraph shut with `format!`.
    ("combustion.rs", include_str!("../src/combustion.rs")),
    // The typed refusal for a solid standing above where it melts with no
    // sourced latent heat (`not-modeled.melting-not-modelled`).
    ("melting_range.rs", include_str!("../src/melting_range.rs")),
    (
        "salt_decomposition.rs",
        include_str!("../src/salt_decomposition.rs"),
    ),
    ("sulfur_iv.rs", include_str!("../src/sulfur_iv.rs")),
    // AN-004: the editorial starch-bound iodine pool in `inspect`
    // (`not-modeled.starch-iodine-binding-stoichiometry`).
    (
        "iodine_chemistry.rs",
        include_str!("../src/iodine_chemistry.rs"),
    ),
];

/// Every `#[cfg(test)] mod … { … }` removed, braces matched.
///
/// A fixture is not a sentence the engine says, and scanning one costs
/// this gate in both directions. `family.rs`'s fake oracle builds a
/// `Phrase` whose key is a `const` rather than a literal, so the scanner
/// below reads the ENGLISH as the key and demands a translation for a
/// sentence; `bench.rs`'s react-diagnostic fixture raises a gap under a
/// deliberately made-up key. Neither is prose anybody reads, and neither
/// belongs in the denominator.
///
/// Cut by braces rather than at the first `#[cfg(test)]`, because a test
/// module is not always the last thing in a file — `kinetics.rs` has one
/// at line 1294 and a thousand lines of engine after it.
fn without_test_modules(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    loop {
        let Some(at) = text[i..].find("#[cfg(test)]").map(|n| i + n) else {
            out.push_str(&text[i..]);
            return out;
        };
        out.push_str(&text[i..at]);
        let Some(open) = text[at..].find('{').map(|n| at + n) else {
            return out;
        };
        let mut j = open + 1;
        let mut depth = 1usize;
        for (offset, c) in text[j..].char_indices() {
            match c {
                '{' => depth += 1,
                '}' => depth -= 1,
                _ => {}
            }
            if depth == 0 {
                j += offset + c.len_utf8();
                break;
            }
        }
        i = j;
    }
}

/// `Phrase::new("key", "english …"` and the `bare` form, as (key, en).
///
/// A regex would need a crate; the shape is fixed enough to scan for.
fn phrase_arguments(mut rest: &str) -> Option<(String, String)> {
    // Comments between the opener and first argument are not arguments.
    loop {
        rest = rest.trim_start();
        if let Some(comment) = rest.strip_prefix("//") {
            rest = comment.split_once('\n')?.1;
        } else {
            break;
        }
    }
    let (key, after_key) = if rest.starts_with('"') {
        next_literal(rest)?
    } else {
        let (argument, after) = rest.split_once(',')?;
        let argument = argument.trim();
        match argument {
            // Resolve the production constant itself, without duplicating
            // its key or mistaking the next English literal for that key.
            "kerotakis_core::family::UNNAMEABLE_PRODUCT" | "UNNAMEABLE_PRODUCT" => (
                kerotakis_core::family::UNNAMEABLE_PRODUCT.to_string(),
                after,
            ),
            "BRINE_RETAINED_AT_BOUNDARY" => (
                kerotakis_core::solve::BRINE_RETAINED_AT_BOUNDARY.to_string(),
                after,
            ),
            _ if argument.contains('(')
                || argument
                    .rsplit("::")
                    .next()
                    .unwrap_or(argument)
                    .chars()
                    .any(|c| c.is_ascii_lowercase()) =>
            {
                // Computed table keys remain covered by their table gates.
                return None;
            }
            _ => panic!("unresolved static Phrase key: {argument}"),
        }
    };
    let (english, _) = next_literal(after_key)?;
    Some((key, english))
}

fn phrase_literals() -> Vec<(&'static str, String, String)> {
    let mut out = Vec::new();
    // Guarded at the end: a scanner that matches nothing makes every
    // gate built on it pass. `rustfmt` moving a key onto its own line
    // already broke one marker like this in `engine-locale-lint.py`, and
    // there the symptom was silence.
    for (file, src) in COMPOSERS {
        let src = without_test_modules(src);
        for opener in ["Phrase::new(", "Phrase::bare("] {
            let mut rest: &str = &src;
            while let Some(at) = rest.find(opener) {
                rest = &rest[at + opener.len()..];
                let Some((key, en)) = phrase_arguments(rest) else {
                    continue;
                };
                out.push((*file, key, en));
            }
        }
    }
    assert!(
        out.len() >= 15,
        "the scanner found only {} phrases — the call shape must have \
         changed, and this gate is now checking almost nothing",
        out.len()
    );
    out
}

/// The next `"…"` in `text`, with Rust's line continuations joined, and
/// what follows it.
fn next_literal(text: &str) -> Option<(String, &str)> {
    let open = text.find('"')?;
    let mut out = String::new();
    let mut indices = text[open + 1..].char_indices();
    while let Some((i, c)) = indices.next() {
        match c {
            '"' => return Some((out, &text[open + 1 + i + 1..])),
            '\\' => match indices.next()?.1 {
                '\n' => {
                    // A `\` at end of line: Rust eats the newline and the
                    // indentation that follows it.
                    for (_, c) in indices.by_ref() {
                        if !c.is_whitespace() {
                            out.push(c);
                            break;
                        }
                    }
                }
                'n' => out.push('\n'),
                other => out.push(other),
            },
            other => out.push(other),
        }
    }
    None
}

fn holes(template: &str) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    let mut rest = template;
    while let Some(open) = rest.find('{') {
        let Some(close) = rest[open..].find('}').map(|i| open + i) else {
            break;
        };
        found.insert(rest[open + 1..close].to_string());
        rest = &rest[close + 1..];
    }
    found
}

/// Every key a composer writes exists in every shipped catalogue.
///
/// This is the denominator that makes the percentage honest: it is the
/// count of keys in the SOURCE, not the count of keys in the catalogue.
#[test]
fn every_composed_key_is_translated() {
    let phrases = phrase_literals();
    // A FLOOR against a scanner that stopped matching, not a target. It
    // is 100 because the count is 138 today and the failure this guards
    // against takes it to nearly zero — `rustfmt` moving a key onto its
    // own line did exactly that to the equivalent marker in
    // `engine-locale-lint.py`. I first wrote 150, which is above the
    // real number: a guard set by guessing rather than by counting fails
    // on the day it is added, which is at least the cheap day.
    assert!(
        phrases.len() > 100,
        "only {} composed phrases found across {} files — the scanner \
         stopped matching and this gate is now checking almost nothing",
        phrases.len(),
        COMPOSERS.len()
    );
    for locale in Locale::available().into_iter().filter(|l| !l.is_english()) {
        let missing: Vec<String> = phrases
            .iter()
            .filter(|(_, key, _)| locale.lookup(key).is_none())
            .map(|(file, key, en)| format!("  {key}  ({file})  = \"{en}\""))
            .collect();
        assert!(
            missing.is_empty(),
            "{} of {} sentences the engine composes have no {} translation.\n\
             These are not missing strings in a catalogue — they are the lines\n\
             the engine writes itself, and a reader of {} sees them in English\n\
             inside an otherwise translated lesson.\n\n{}",
            missing.len(),
            phrases.len(),
            locale.code(),
            locale.code(),
            missing.join("\n"),
        );
    }
}

/// A translation may reorder the holes; it may not invent or drop one.
///
/// `Locale::fill` leaves an unknown placeholder as written, so `{vesel}`
/// in a catalogue reaches the screen verbatim. `tools/i18n-holes-lint.py`
/// checks this for `render.rs`; nothing checked it for a `Phrase`.
#[test]
fn a_translation_fills_the_same_holes() {
    for (file, key, en) in phrase_literals() {
        for locale in Locale::available().into_iter().filter(|l| !l.is_english()) {
            let Some(translated) = locale.lookup(&key) else {
                continue; // reported by the test above
            };
            assert_eq!(
                holes(&en),
                holes(translated),
                "{} translation of {key} ({file}) asks for different holes than \
                 the English does.\n  en: {en}\n  {}: {translated}",
                locale.code(),
                locale.code(),
            );
        }
    }
}

/// A file that composes without being declared above is invisible to this
/// gate, so find it.
#[test]
fn unknown_composers_are_declared() {
    let declared: BTreeSet<&str> = COMPOSERS.iter().map(|(name, _)| *name).collect();
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut undeclared = Vec::new();
    let mut stack = vec![dir];
    for adapter in ["kerotakis-phreeqc", "kerotakis-cea", "kerotakis-org"] {
        stack.push(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("..")
                .join(adapter)
                .join("src"),
        );
    }
    while let Some(path) = stack.pop() {
        for entry in std::fs::read_dir(&path).expect("src is readable") {
            let entry = entry.expect("a directory entry");
            let p = entry.path().canonicalize().expect("canonical source path");
            if p.is_dir() {
                stack.push(p);
                continue;
            }
            if p.extension().is_none_or(|e| e != "rs") {
                continue;
            }
            let name = p.file_name().and_then(|n| n.to_str()).unwrap_or_default();
            // `phrase.rs` defines the constructors, and the `Phrase::new`
            // inside `Phrase::bare` is the constructor calling itself
            // rather than a sentence with a key. The one clause that file
            // DOES compose — `look.sentence-join`, the space between two
            // statements — is counted by `tools/engine-locale-lint.py`,
            // which reads it out of the same source.
            let relative = p
                .strip_prefix(
                    std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                        .parent()
                        .unwrap(),
                )
                .expect("workspace source");
            let adapter_name = relative
                .components()
                .next()
                .unwrap()
                .as_os_str()
                .to_str()
                .unwrap();
            let label = if adapter_name == "kerotakis-core" {
                name.to_string()
            } else {
                format!("{adapter_name}/{name}")
            };
            if (adapter_name == "kerotakis-core" && name == "phrase.rs")
                || declared.contains(label.as_str())
            {
                continue;
            }
            let text = without_test_modules(&std::fs::read_to_string(&p).expect("a source file"));
            if text.contains("Phrase::new(") || text.contains("Phrase::bare(") {
                undeclared.push(label);
            }
        }
    }
    assert!(
        undeclared.is_empty(),
        "these files compose sentences but are not in COMPOSERS, so nothing \
         checks that their keys are translated: {undeclared:?}"
    );
}

/// The curated corrosion verdicts, keyed by the lot source they answer
/// about.
///
/// Same shape and same argument as the solvent verdicts below: reviewed
/// paragraphs with no holes, so the key names the ROW. The scanner
/// cannot see them — there is no key literal — so the tables are the
/// denominator, read from the `const`s the engine uses. A barrier added
/// without a translation fails here on the commit that adds it.
#[test]
fn every_curated_corrosion_verdict_is_translated() {
    use kerotakis_core::corrosion::{BARRIERS, ELECTROLYTE_CREEP};
    let rows: Vec<(&str, &str)> = BARRIERS
        .iter()
        .map(|b| ("corrosion-barrier", b.lot_source))
        .chain(
            ELECTROLYTE_CREEP
                .iter()
                .map(|c| ("corrosion-creep", c.lot_source)),
        )
        .collect();
    assert!(
        rows.len() >= 3,
        "only {} curated corrosion rows — a table moved and this gate is \
         checking almost nothing",
        rows.len()
    );
    for locale in Locale::available().into_iter().filter(|l| !l.is_english()) {
        let missing: Vec<String> = rows
            .iter()
            .filter(|(section, lot)| {
                let id = lot.strip_prefix("material recipe ").unwrap_or(lot);
                locale.lookup(&format!("{section}.{id}")).is_none()
            })
            .map(|(section, lot)| format!("  {section}.{lot}"))
            .collect();
        assert!(
            missing.is_empty(),
            "{} of {} curated corrosion verdicts have no {} translation:\n{}",
            missing.len(),
            rows.len(),
            locale.code(),
            missing.join("\n"),
        );
    }
}

/// The curated organic-solvent verdicts, whose key is built from the table
/// row rather than written as a literal.
///
/// The static scanner above cannot see these — there is no key literal to
/// find — so the table itself is the denominator, read from the `const`
/// the engine actually uses. A metal added to `INERT_IN_SOLVENT` without
/// German fails here on the commit that added it.
#[test]
fn every_curated_solvent_verdict_is_translated() {
    use kerotakis_core::nonaqueous::INERT_IN_SOLVENT;
    for locale in Locale::available().into_iter().filter(|l| !l.is_english()) {
        let missing: Vec<String> = INERT_IN_SOLVENT
            .iter()
            .filter(|(metal, solvent, _)| {
                locale
                    .lookup(&format!("inert-in-solvent.{metal}-{solvent}"))
                    .is_none()
            })
            .map(|(metal, solvent, why)| format!("  {metal}-{solvent} = \"{why}\""))
            .collect();
        assert!(
            missing.is_empty(),
            "{} of {} curated solvent verdicts have no {} translation:\n{}",
            missing.len(),
            INERT_IN_SOLVENT.len(),
            locale.code(),
            missing.join("\n"),
        );
    }
}

// --- The dynamic half: a real beaker, walked.

fn unresolved(clause: &Phrase, locale: Locale, out: &mut Vec<String>) {
    if locale.lookup(&clause.key).is_none() {
        out.push(format!("phrase {}  = \"{}\"", clause.key, clause.en));
    }
    for (_, slot) in &clause.slots {
        unresolved_slot(slot, locale, out);
    }
}

fn unresolved_slot(slot: &Slot, locale: Locale, out: &mut Vec<String>) {
    match slot {
        Slot::Text { .. } | Slot::Number { .. } => {}
        Slot::Term { section, en } => {
            if locale.lookup(&format!("{section}.{en}")).is_none() {
                out.push(format!("term {section}.{en}"));
            }
        }
        Slot::Phrase { phrase } => unresolved(phrase, locale, out),
        Slot::List { items } => {
            for item in items {
                unresolved_slot(item, locale, out);
            }
        }
    }
}

fn beaker(items: &[(&str, f64, Phase)]) -> Vessel {
    let mut v = Vessel::new(VesselId(0), "beaker");
    for (key, moles, phase) in items {
        v.deposit(SpeciesId::new(key), Moles(*moles), *phase);
    }
    v
}

/// The owner's own playback, in reverse: look at a beaker and check that
/// nothing in the sentence is still English.
#[test]
fn no_english_reaches_a_german_look() {
    let de = Locale::parse("de");
    let scenes: Vec<(&str, Vessel)> = vec![
        ("an empty beaker", Vessel::new(VesselId(0), "beaker")),
        ("water", beaker(&[("water", 5.55, Phase::Liquid)])),
        (
            "copper sulfate",
            beaker(&[
                ("water", 5.55, Phase::Liquid),
                ("Cu+2", 0.05, Phase::Aqueous),
            ]),
        ),
        (
            "a silver chloride precipitate",
            beaker(&[("water", 5.55, Phase::Liquid), ("AgCl", 0.01, Phase::Solid)]),
        ),
        (
            "zinc and copper at the bottom",
            beaker(&[
                ("water", 5.55, Phase::Liquid),
                ("Zn", 0.02, Phase::Solid),
                ("Cu", 0.01, Phase::Solid),
            ]),
        ),
        (
            "gas coming off",
            beaker(&[("water", 5.55, Phase::Liquid), ("CO2", 0.05, Phase::Gas)]),
        ),
        (
            "dilute permanganate",
            beaker(&[
                ("water", 55.5, Phase::Liquid),
                ("MnO4-", 1e-5, Phase::Aqueous),
            ]),
        ),
    ];
    let mut faults: Vec<String> = Vec::new();
    for (what, vessel) in &scenes {
        let seen = appearance::observe(vessel);
        assert!(
            !seen.clauses.is_empty(),
            "{what}: observed nothing to say, so this scene checks nothing"
        );
        let mut here = Vec::new();
        for clause in &seen.clauses {
            unresolved(clause, de, &mut here);
        }
        for note in &seen.notes {
            unresolved(note, de, &mut here);
        }
        for fault in here {
            faults.push(format!("  {what}: {fault}"));
        }
        // And the whole point: the German is not the English.
        assert_ne!(
            seen.say(de),
            seen.words,
            "{what}: the German look line is identical to the English one"
        );
    }
    assert!(
        faults.is_empty(),
        "German is missing {} of the parts these look lines are made of:\n{}",
        faults.len(),
        faults.join("\n"),
    );
}

/// The owner's line, end to end: *v1 Zink reagiert nicht — zinc should
/// dissolve in this acid by the series…*
///
/// The refusal's NAME was German and its REASON was not, in the same
/// sentence, which is what made it worth a task of its own.
#[test]
fn the_inert_verdict_explains_itself_in_german() {
    use kerotakis_core::ops::Event;
    use kerotakis_core::{render_events_in, Register};

    let reason = Phrase::new(
        "inert.hydrogen-overpotential",
        "{name} should dissolve in this acid by the series (driving force {driving} V), but hydrogen has to form on {name}, and on that surface it costs an overpotential of about {eta} V. Kinetically blocked on the timescale of a lesson, not thermodynamically inert — the difference between a bench and a battery",
        vec![
            ("name".to_string(), Slot::term("species", "zinc")),
            ("driving".to_string(), Slot::number("+0.62".to_string())),
            ("eta".to_string(), Slot::number("0.72".to_string())),
        ],
    );
    let english = reason.render(Locale::EN);
    let event = Event::Inert {
        vessel: VesselId(0),
        species: SpeciesId::new("Zn"),
        why: english.clone(),
        computed: true,
        spent: None,
        reason: Some(reason),
    };
    // The English is generated from the very template a translation
    // replaces, so the codex entry that quotes it verbatim still matches.
    assert!(
        english
            .starts_with("zinc should dissolve in this acid by the series (driving force +0.62 V)"),
        "{english}"
    );

    let de = Locale::parse("de");
    let line = render_events_in(&[event], Register::LV2, de).join(" ");
    assert!(
        line.contains("Überspannung") && line.contains("Triebkraft"),
        "the reason should be German: {line}"
    );
    assert!(
        !line.contains("should dissolve") && !line.contains("overpotential"),
        "English survived into the German verdict: {line}"
    );
    // German writes +0,62 V. The precision is the engine's decision and
    // the separator is the reader's, and this is where they meet.
    assert!(line.contains("+0,62"), "{line}");
}

/// An `Appearance` that predates the clause list — replayed from an old
/// event, or hand-built by a test — still says something.
#[test]
fn an_appearance_without_clauses_falls_back_to_its_english() {
    let seen = appearance::Appearance {
        spectral_gaps: Vec::new(),
        optical_ph_gaps: Vec::new(),
        liquid: None,
        cloudiness: 0.0,
        deposit: None,
        bubbling: false,
        words: "The beaker is empty.".to_string(),
        clauses: Vec::new(),
        notes: Vec::new(),
    };
    assert_eq!(seen.say(Locale::parse("de")), "The beaker is empty.");
}

/// The short labels the scene looks up by VALUE, checked against the
/// tables the engine actually uses.
///
/// `Slot::term("polymer", gel.polymer)` names no key a scanner can see, so
/// the static half above is blind to it — the same hole
/// `every_curated_solvent_verdict_is_translated` fills for the solvent
/// table. The denominator is the `const` and the source, never the
/// catalogue: a polymer or a substrate added without German fails here on
/// the commit that adds it.
#[test]
fn every_scene_term_table_is_translated() {
    let mut wanted: Vec<(String, String)> = kerotakis_core::gel::GEL_PAIRS
        .iter()
        .map(|pair| ("polymer".to_string(), pair.polymer.to_string()))
        .collect();
    // `enzyme_activity::PROFILES` is private, so the substrate names are
    // read out of the source the way the phrase keys above are. Reading
    // them from `de.toml` instead would be the #505 mistake exactly: a
    // denominator that grows only when someone remembers to grow it.
    let src = include_str!("../src/enzyme_activity.rs");
    let mut rest = src;
    while let Some(at) = rest.find("substrate: \"") {
        rest = &rest[at + "substrate: ".len()..];
        if let Some((value, after)) = next_literal(rest) {
            wanted.push(("substrate".to_string(), value));
            rest = after;
        }
    }
    assert!(
        wanted.len() >= 6,
        "found only {} scene terms — a table moved and this gate is now \
         checking almost nothing",
        wanted.len()
    );
    for locale in Locale::available().into_iter().filter(|l| !l.is_english()) {
        let missing: Vec<String> = wanted
            .iter()
            .filter(|(section, en)| locale.lookup(&format!("{section}.{en}")).is_none())
            .map(|(section, en)| format!("  {section}.{en}"))
            .collect();
        assert!(
            missing.is_empty(),
            "{} of {} scene terms have no {} translation:\n{}",
            missing.len(),
            wanted.len(),
            locale.code(),
            missing.join("\n"),
        );
    }
}

/// The half of the observation the WEB reader actually meets.
///
/// `no_english_reaches_a_german_look` walks what `appearance::observe`
/// composes. The scene appends its own sentences after those, and until
/// I18N-11 every one of them was a finished English `format!` — so the
/// look line in the notebook was German and the caption under the drawn
/// vessel, which is the same observation, was half English. This walks the
/// scene's own notes.
#[test]
fn no_english_reaches_a_german_scene_caption() {
    let de = Locale::parse("de");
    // Poly(vinyl alcohol) and borax: the gel note, plus the polymer term
    // that only a value lookup can reach.
    let mut gel = Vessel::new(VesselId(0), "beaker");
    gel.deposit(SpeciesId::new("PVA"), Moles(0.25), Phase::Solid);
    gel.deposit(SpeciesId::new("Na2B4O7"), Moles(0.001), Phase::Liquid);

    let painted = scene::scene_vessel(&gel);
    assert!(
        !painted.notes.is_empty(),
        "the gel beaker produced no scene notes, so this gate checks nothing"
    );
    let mut faults = Vec::new();
    for clause in painted.clauses.iter().chain(painted.notes.iter()) {
        unresolved(clause, de, &mut faults);
    }
    assert!(
        faults.is_empty(),
        "German is missing {} of the parts the scene caption is made of:\n{}",
        faults.len(),
        faults.join("\n"),
    );
    let german = painted.say(de);
    assert_ne!(
        german, painted.words,
        "the German caption is identical to the English one"
    );
    assert!(
        !german.contains("translucent cohesive gel"),
        "English survived into the German caption: {german}"
    );
    // And the whole scene, the way a host gets it.
    let localized = scene::localize(&scene::scene_of(&[gel]), de);
    assert_eq!(localized.vessels[0].words, german);
}

/// A scene from before the clause list existed still says something.
#[test]
fn a_scene_vessel_without_clauses_falls_back_to_its_english() {
    let mut v = scene::scene_vessel(&Vessel::new(VesselId(0), "beaker"));
    let english = v.words.clone();
    v.clauses.clear();
    v.notes.clear();
    assert_eq!(v.say(Locale::parse("de")), english);
}

/// The gap event explains itself in German (I18N-10).
///
/// The companion of `the_inert_verdict_explains_itself_in_german` above,
/// one event along. `Event::not_modeled` generates the English `what` from
/// the recipe rather than taking it as a second argument, which is the
/// invariant #626 wrote by hand at six call sites and this migration has
/// eighty-two of: written by hand, the two copies drift, and the codex
/// entries that quote a refusal verbatim then fail one at a time.
#[test]
fn a_gap_explains_itself_in_german() {
    use kerotakis_core::ops::{Event, NotModelledCause};
    use kerotakis_core::{render_events_in, Register};

    let fixed = Event::not_modeled(
        VesselId(0),
        NotModelledCause::NothingToActOn,
        Phrase::bare(
            "not-modeled.nothing-to-evaporate",
            "nothing to evaporate — no water in the vessel",
        ),
    );
    let Event::NotYetModeled { what, .. } = &fixed else {
        panic!("not_modeled builds a NotYetModeled");
    };
    assert_eq!(
        what, "nothing to evaporate — no water in the vessel",
        "the English must be the recipe's own, not a second copy of it"
    );

    let de = Locale::parse("de");
    let line = render_events_in(&[fixed], Register::LV2, de).join(" ");
    assert!(line.contains("nichts zu verdampfen"), "{line}");
    assert!(!line.contains("nothing to evaporate"), "{line}");

    // And the half `[refusal]` could never reach: a gap with a HOLE in it.
    // The number arrives with the reader's separator, which is the whole
    // difference between a recipe and a finished sentence.
    let held = Event::not_modeled(
        VesselId(0),
        NotModelledCause::RateNotModelled,
        Phrase::new(
            "not-modeled.fizz-rate-near-barrier",
            "how fast {name} fizzes: the driving force clears the hydrogen overpotential on {name} by only {margin} V, and a rate that close to its barrier is not something this lab computes — it reacts, slowly",
            vec![
                ("name".to_string(), Slot::term("species", "zinc")),
                ("margin".to_string(), Slot::number("0.03".to_string())),
            ],
        ),
    );
    let line = render_events_in(&[held], Register::LV2, de).join(" ");
    assert!(line.contains("Überspannung"), "{line}");
    assert!(
        line.contains("0,03"),
        "the German decimal separator: {line}"
    );
    assert!(!line.contains("how fast"), "English survived: {line}");
}

/// A gap written before the recipe existed still says something.
#[test]
fn a_gap_without_a_recipe_falls_back_to_its_english() {
    use kerotakis_core::ops::{Event, NotModelledCause};
    use kerotakis_core::{render_events_in, Register};

    // `[refusal]` is keyed by the English, and remains the fallback for
    // every site this migration has not reached yet.
    let event = Event::NotYetModeled {
        vessel: VesselId(0),
        what: "nothing here at all".to_string(),
        cause: NotModelledCause::NothingToActOn,
        reason: None,
        beside_a_visible_change: false,
    };
    let line = render_events_in(&[event], Register::LV2, Locale::parse("de")).join(" ");
    assert!(line.contains("nothing here at all"), "{line}");
}

#[test]
fn kinetic_catalyst_names_are_localized_in_every_register() {
    let event = kerotakis_core::Event::Reacted {
        vessel: VesselId(0),
        reaction: "peroxide-decomposition".into(),
        equation: "2 H2O2 -> 2 H2O + O2".into(),
        moles: Moles(0.001),
        seconds: 1.0,
        catalyst: Some("potassium iodide".into()),
        activation_energy: 56000.0,
    };
    for locale in Locale::available().into_iter().filter(|l| !l.is_english()) {
        let expected = locale
            .lookup("species.potassium iodide")
            .expect("catalogued catalyst");
        for level in 1..=3 {
            let text = kerotakis_core::render::render_event_in(
                &event,
                kerotakis_core::render::Register(level),
                locale,
            );
            assert!(
                text.contains(expected),
                "{} level {level}: {text}",
                locale.code()
            );
            assert!(!text.contains("potassium iodide"), "{text}");
        }
    }
}

#[test]
fn kinetic_reaction_display_names_cover_the_registry_and_render_heat() {
    for locale in Locale::available().into_iter().filter(|l| !l.is_english()) {
        for reaction in kerotakis_core::kinetics::REGISTRY {
            let key = format!("kinetic-reaction.{}", reaction.id);
            let expected = locale
                .lookup(&key)
                .unwrap_or_else(|| panic!("{} missing {key}", locale.code()));
            let event = kerotakis_core::Event::ReactionHeatReleased {
                vessel: VesselId(0),
                reaction: reaction.id.into(),
                energy_j: 0.13,
            };
            let text = kerotakis_core::render::render_event_in(
                &event,
                kerotakis_core::render::Register(3),
                locale,
            );
            assert!(text.contains(expected), "{text}");
            assert!(!text.contains(reaction.id), "{text}");
        }
    }
}

#[test]
fn production_constant_phrase_keys_resolve_without_using_the_english_as_a_key() {
    let (key, english) = phrase_arguments("// production key\n kerotakis_core::family::UNNAMEABLE_PRODUCT, \"family {family} cannot name {smiles}\", vec![]").expect("constant phrase");
    assert_eq!(key, kerotakis_core::family::UNNAMEABLE_PRODUCT);
    assert_eq!(english, "family {family} cannot name {smiles}");
    assert!(
        phrase_arguments("&format!(\"inert.{}\", solute), \"unchanged table verdict\"").is_none()
    );
}

#[test]
#[should_panic(expected = "unresolved static Phrase key")]
fn an_unresolved_static_phrase_key_fails_closed() {
    phrase_arguments("UNREGISTERED_KEY, \"must not silently leave the denominator\"");
}
