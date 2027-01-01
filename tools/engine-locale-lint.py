#!/usr/bin/env python3
"""How much of the ENGINE's own prose is translatable yet (I18N-5).

`tools/codex-locale-lint.py` measures the catalogue. This measures the
other half: the sentences `crates/kerotakis-core/src/render.rs` composes
itself, which no amount of `_de` keys in the codex can reach.

Two different numbers, and the second is the one that matters:

  reachable  — literals that go through `locale.t` / `locale.fill`, so a
               catalogue CAN translate them
  translated — of those, how many each shipped language actually carries

A literal still inside a bare `format!` is not merely untranslated; it is
untranslatABLE, and no amount of work in a .toml will change that. That is
why the two are counted separately: the first is a code change, the second
is a translation.

    python3 tools/engine-locale-lint.py
    python3 tools/engine-locale-lint.py --check   # non-zero if a key is orphaned

The check is deliberately NOT "fail below N% translated". A partial
translation is the intended state — every string falls back to English on
its own — so a coverage floor would only encourage machine-filling the
catalogue to make a number go green.
"""

from __future__ import annotations

import collections
import pathlib
import re
import sys
import tomllib

ROOT = pathlib.Path(__file__).resolve().parent.parent
RENDER = ROOT / "crates/kerotakis-core/src/render.rs"
# The grammar reads whole catalogue SECTIONS backwards, to learn what a
# learner may type. Those keys reach no call site in render.rs and are not
# orphans; this is where they are used.
SCRIPT = ROOT / "crates/kerotakis-core/src/script.rs"
# The bench's refusals do not go through `render.rs` at all: they are the
# reason an operator did NOTHING, so there is no event to render. They name
# their key at the point they are constructed, and the host renders them in
# the session's locale on the way out. Same catalogue, same fallback, other
# file — so this lint has to read two sources or it reports every refusal
# key as an orphan.
BENCH = ROOT / "crates/kerotakis-core/src/bench.rs"
# I18N-7/8. The sentences the engine BUILDS reach no call site in
# `render.rs` either: `appearance.rs` composes what a vessel looks like and
# the solvers compose why a metal did not react, each as a `Phrase` — a
# key, its English, and the slots — emitted in the EVENT and rendered by
# whichever host is reading. Before this list existed, every `look` line
# and every inert verdict was invisible to this lint in both directions:
# unreachable prose it did not count, and catalogue keys it would have
# called orphans.
COMPOSERS = [
    ROOT / "crates/kerotakis-core/src/acid_endpoint.rs",
    ROOT / "crates/kerotakis-core/src/carbonate_endpoint.rs",
    ROOT / "crates/kerotakis-core/src/chlorine.rs",
    ROOT / "crates/kerotakis-core/src/nitrogen_oxides.rs",
    ROOT / "crates/kerotakis-core/src/nitrate_decomposition.rs",
    ROOT / "crates/kerotakis-core/src/sulfide_synthesis.rs",
    ROOT / "crates/kerotakis-core/src/haloform.rs",
    ROOT / "crates/kerotakis-core/src/dry_reactions.rs",
    ROOT / "crates/kerotakis-core/src/permanganate.rs",
    ROOT / "crates/kerotakis-core/src/potential_redox.rs",
    ROOT / "crates/kerotakis-core/src/appearance.rs",
    ROOT / "crates/kerotakis-core/src/complex_optics.rs",
    ROOT / "crates/kerotakis-core/src/aqueous_continuation.rs",
    ROOT / "crates/kerotakis-core/src/amphoteric.rs",
    ROOT / "crates/kerotakis-core/src/displacement.rs",
    ROOT / "crates/kerotakis-core/src/flame.rs",
    ROOT / "crates/kerotakis-core/src/starch_amylase.rs",
    ROOT / "crates/kerotakis-core/src/biuret.rs",
    ROOT / "crates/kerotakis-core/src/reducing_sugar.rs",
    ROOT / "crates/kerotakis-core/src/concentrated_sulfuric.rs",
    ROOT / "crates/kerotakis-core/src/dryness.rs",
    ROOT / "crates/kerotakis-core/src/hmix.rs",
    ROOT / "crates/kerotakis-core/src/melting_range.rs",
    ROOT / "crates/kerotakis-core/src/salt_decomposition.rs",
    ROOT / "crates/kerotakis-core/src/iodine_chemistry.rs",
    ROOT / "crates/kerotakis-core/src/solve.rs",
    ROOT / "crates/kerotakis-core/src/solve/state.rs",
    ROOT / "crates/kerotakis-core/src/solve/phase.rs",
    ROOT / "crates/kerotakis-core/src/solve/honesty.rs",
    ROOT / "crates/kerotakis-core/src/nonaqueous.rs",
    ROOT / "crates/kerotakis-core/src/layers.rs",
    # I18N-11. `scene.rs` composes the sentences the WEB bench paints from
    # — the caption under a drawn vessel and its accessibility text — and
    # those never pass through `render.rs` at all. Ten of them were still a
    # bare `format!` after I18N-7 had made the clause they were glued to
    # translatable, which is exactly the shape this lint exists to count.
    ROOT / "crates/kerotakis-core/src/scene.rs",
    # I18N-10, tranche by tranche. A file joins this list on the commit
    # that gives its first `Event::NotYetModeled` a `reason`.
    ROOT / "crates/kerotakis-core/src/selectivity.rs",
    ROOT / "crates/kerotakis-core/src/gas_tests.rs",
    ROOT / "crates/kerotakis-core/src/clock.rs",
    ROOT / "crates/kerotakis-core/src/family.rs",
    ROOT / "crates/kerotakis-core/src/bench.rs",
    ROOT / "crates/kerotakis-core/src/bench/cool.rs",
    ROOT / "crates/kerotakis-core/src/bench/electrolyse.rs",
    ROOT / "crates/kerotakis-core/src/bench/extract.rs",
    ROOT / "crates/kerotakis-core/src/bench/gas.rs",
    ROOT / "crates/kerotakis-core/src/bench/measure.rs",
    ROOT / "crates/kerotakis-core/src/bench/react.rs",
    ROOT / "crates/kerotakis-core/src/bench/separation.rs",
    ROOT / "crates/kerotakis-core/src/bench/titrate.rs",
    # I18N-12. `corrosion.rs` composes four verdicts and three clauses;
    # `chart.rs` names the axes and the title of a drawn curve. Both were
    # finished English until a French transcript showed them, and both
    # are invisible here until they are listed — the orphan report is how
    # this lint says a file is missing, and it said it about eleven keys.
    ROOT / "crates/kerotakis-core/src/corrosion.rs",
    ROOT / "crates/kerotakis-core/src/chart.rs",
    # I18N-10's tail. `states.rs` and `volatility.rs` compose a refusal a
    # solver passes through; `aqueous.rs` and `phase_diagnostics.rs` are
    # the aqueous crate's own nine and one; `family_oracle.rs` is where
    # the structural oracle's refusal is written, one crate away from the
    # router that speaks it. A file joins this list on the commit that
    # gives its first refusal a `Phrase` — leave one off and its keys are
    # reported as orphans in one direction and vanish from the
    # denominator in the other, which is #505's scar exactly.
    ROOT / "crates/kerotakis-core/src/states.rs",
    ROOT / "crates/kerotakis-core/src/volatility.rs",
    ROOT / "crates/kerotakis-phreeqc/src/aqueous.rs",
    ROOT / "crates/kerotakis-phreeqc/src/aqueous/pass.rs",
    ROOT / "crates/kerotakis-phreeqc/src/aqueous/setup.rs",
    ROOT / "crates/kerotakis-phreeqc/src/aqueous/readback.rs",
    ROOT / "crates/kerotakis-phreeqc/src/aqueous/rebuild.rs",
    ROOT / "crates/kerotakis-phreeqc/src/aqueous/closure.rs",
    ROOT / "crates/kerotakis-phreeqc/src/aqueous/crystal.rs",
    ROOT / "crates/kerotakis-phreeqc/src/aqueous/input.rs",
    ROOT / "crates/kerotakis-phreeqc/src/aqueous/partition.rs",
    ROOT / "crates/kerotakis-phreeqc/src/aqueous/projection.rs",
    ROOT / "crates/kerotakis-phreeqc/src/aqueous/characterize.rs",
    ROOT / "crates/kerotakis-phreeqc/src/aqueous/routing.rs",
    ROOT / "crates/kerotakis-phreeqc/src/activity_range.rs",
    ROOT / "crates/kerotakis-phreeqc/src/inventory.rs",
    ROOT / "crates/kerotakis-core/src/orchestrator.rs",
    ROOT / "crates/kerotakis-phreeqc/src/phase_diagnostics.rs",
    ROOT / "crates/kerotakis-org/src/family_oracle.rs",
    ROOT / "crates/kerotakis-core/src/kinetics.rs",
    # The redox pair table names the pairs it cannot price, and the medium
    # that blocks the ones it can, as a `Phrase` on its own events.
    ROOT / "crates/kerotakis-core/src/halogen_redox.rs",
    ROOT / "crates/kerotakis-core/src/sulfur_iv.rs",
    ROOT / "crates/kerotakis-core/src/thermal_chemistry.rs",
    # `Provenance.routing` — why one dataset answered and not another —
    # was the third instance of the same defect, and it is composed in
    # four files rather than one: the aqueous router chooses the dataset,
    # the electrode pass nests that choice inside its own sentence, and
    # the two combustion routes each say why they answered. A file that
    # composes a routing clause belongs here for the same reason a file
    # that composes a refusal does.
    ROOT / "crates/kerotakis-core/src/combustion.rs",
    ROOT / "crates/kerotakis-cea/src/thermal.rs",
    # `Provenance.dataset` and `.model` — WHICH dataset answered and which
    # model it applies — were the fifth and last instance of the same
    # defect, and the model half is composed HERE: `ActivityModel::phrase`
    # is the only place the three activity-model descriptions exist. The
    # dataset half is composed in `aqueous.rs`, already listed above. A
    # file that composes a provenance clause belongs here for the same
    # reason a file that composes a routing clause does — and this is the
    # first composer outside `kerotakis-core` and `kerotakis-cea`, which is
    # why the glob above it is a LIST and not a directory walk.
    ROOT / "crates/kerotakis-phreeqc/src/dbindex.rs",
    # The particle drawing's captions. `Census::render` took a `Register`
    # and no `Locale` at all until 2026-09-18, so a German session drew its
    # particles under English captions — and because this file was not in
    # this list, the lint could not see that either. A surface invisible to
    # the instrument that counts surfaces is the #505 shape once more, and
    # it is why the tail `", and {n} more"` outlived the I18N-10 sweep.
    ROOT / "crates/kerotakis-core/src/particles.rs",
    # Electrode-local observations and hypochlorite luminol wording.
    ROOT / "crates/kerotakis-core/src/electrochem.rs",
    ROOT / "crates/kerotakis-core/src/chemiluminescence.rs",
    ROOT / "crates/kerotakis-core/src/locality.rs",
    ROOT / "crates/kerotakis-core/src/apparatus_geometry.rs",
    ROOT / "crates/kerotakis-core/src/sensory.rs",
    # corpus B shelf/food/biopolymer and paper/apparatus observations.
    ROOT / "crates/kerotakis-core/src/food.rs",
    ROOT / "crates/kerotakis-core/src/biopolymer.rs",
    ROOT / "crates/kerotakis-core/src/surface_tension.rs",
    ROOT / "crates/kerotakis-core/src/paper.rs",
    ROOT / "crates/kerotakis-core/src/kit_apparatus.rs",
    # `kero explain` is a CLI command whose labels live in the ENGINE
    # catalogue under `[explain]`, because a CLI catalogue of its own would
    # make adding French three files per language instead of two. It is
    # here so those keys are COUNTED — the unreachable-literal report reads
    # `render.rs` alone, so the CLI's remaining English (every other command
    # it prints) is not reported from here and remains its own question.
    ROOT / "crates/kerotakis-cli/src/explain.rs",
    ROOT / "crates/kerotakis-cli/src/main.rs",
    ROOT / "crates/kerotakis-cli/src/repl.rs",
]
# `phrase.rs` asks the catalogue for the list grammar and the punctuation
# by name, the ordinary `locale.t` way.
PHRASE = ROOT / "crates/kerotakis-core/src/phrase.rs"
CATALOGUES = ROOT / "crates/kerotakis-core/i18n"

# I18N-10. `Event::NotYetModeled.what` is a finished English sentence, the
# same defect `Inert.why` was one event along, and it is built at sites
# scattered across four crates. The denominator is therefore the SOURCE —
# every construction of the variant outside a test module — and never the
# number of `refusal.*` rows a catalogue happens to carry, which is the
# denominator that let #505 report `models.toml` at 100% German over 325
# English strings. A site counts as done when it carries `reason: Some(…)`.
REFUSAL_EVENT = "Event::NotYetModeled {"

# `locale.t("vessel.open", ", open to atmosphere")` and the fill() form.
CALL = re.compile(r'locale\s*\.\s*(?:t|fill)\s*\(\s*"([^"]+)"\s*,\s*"((?:[^"\\]|\\.)*)"')
# A bare user-facing literal. Newlines are excluded from the character
# class on purpose: `[^"\\]` matches them, so the pattern would span from
# the end of one string to the start of the next across a multi-line
# format! and report the code between them as prose.
LITERAL = re.compile(r'"((?:[^"\\\n]|\\.){6,})"')

# ...and the same question asked of a `format!`'s TEMPLATE, which is the
# half `LITERAL` cannot answer.
#
# `LITERAL` reads every string in the file, code included, so `PROSE`
# below has to be strict enough that `, &vessel.to_string()), (` — the
# text BETWEEN two literals on one line — is not reported as English. Two
# adjacent words is that threshold, and it is the right one for a scanner
# with no idea what it is looking at.
#
# The cost is a sentence whose words are all separated by holes.
# `"{vessel}: {reaction} released {energy_j:.2} J"` carries exactly one
# English word and no two of its words are adjacent, so it read as
# not-prose and sat outside the denominator. Fifteen lines hid in that
# gap until I18N-13 — one of them at lv1, one at lv2 — while this file
# reported zero.
#
# A `format!`'s first argument is a TEMPLATE by construction, never code,
# so it can be judged on its own terms: blank the holes, and a single
# English word is enough. This is the #505 shape once more and in its
# purest form — the instrument could not see a surface, so the surface
# did not exist.
FORMAT_TEMPLATE = re.compile(r'format!\(\s*\n?\s*"((?:[^"\\\n]|\\.)*)"')
HOLE = re.compile(r"\{[^}]*\}")
# `format!("species.{english}")` builds a lookup KEY, not a sentence.
LOOKUP_KEY = re.compile(r"^[a-z][\w-]*(?:\.[\w-]+)*\.\{")
# A word that is the same in every language this ships, so its presence
# says nothing about whether the template is prose.
UNITS = frozenset(
    {"mol", "kJ", "Pa", "kPa", "mg", "mL", "cm", "atm", "rpm", "nm", "kgw"}
)
WORD = re.compile(r"[A-Za-z][A-Za-z'-]{2,}")

# `locale.lookup(&format!("glassware.{}", …))`: keys under a prefix looked
# up this way never appear as a literal at a call site, so they are used
# even though nothing names them. Reporting them as orphans is the lint
# being wrong about a legitimate pattern, and a lint that cries wolf on a
# legitimate pattern is one people learn to ignore.
DYNAMIC = re.compile(r'locale\s*\.\s*lookup\s*\(\s*&?\s*format!\s*\(\s*"([\w.-]+)\.\{')

# `locale.section("script-verb")` — the whole section, read backwards by
# the command grammar. Every key under such a prefix is used by
# definition, and none of them is ever named at a call site.
SECTION = re.compile(r'\.\s*section\s*\(\s*"([\w.-]+)"')
# …and the sections it reads from a list rather than one at a time. Every
# section the grammar owns is named `script-*`, which is the convention
# that makes this answerable at all.
SECTION_LITERAL = re.compile(r'"(script-[\w-]+)"')

# `Refusal::new("error.no-such-vessel", "no vessel {vessel} — …")` — the
# same (key, English source) pair `locale.t` takes, written at the point
# the refusal is made rather than at the point it is rendered.
REFUSAL = re.compile(
    r'Refusal::new\(\s*"([^"]+)"\s*,\s*"((?:[^"\\]|\\.)*)"', re.S
)

# `Phrase::new("look.deposit-dry", "there is {what} in the beaker", …)` and
# the no-slot `Phrase::bare` form — the same (key, English) pair, written
# where the sentence is composed rather than where it is rendered.
PHRASE_CALL = re.compile(
    r'Phrase::(?:new|bare)\(\s*"([^"]+)"\s*,\s*"((?:[^"\\]|\\.)*)"', re.S
)
# `Phrase::new(kerotakis_core::family::UNNAMEABLE_PRODUCT, "…", …)`. A key
# two crates share is named by a `const` so the two cannot drift apart,
# and a lint that only reads literals would then drop it out of the
# DENOMINATOR — which is #505's failure in the other direction: the number
# goes green because the work left it. The const's value is resolved from
# the source, never assumed.
PHRASE_CONST = re.compile(
    r'Phrase::(?:new|bare)\(\s*(?:[A-Za-z_][\w]*::)*([A-Z][A-Z0-9_]+)\s*,\s*"((?:[^"\\]|\\.)*)"',
    re.S,
)
CONST_KEY = re.compile(r'const\s+([A-Z][A-Z0-9_]+)\s*:\s*&\s*str\s*=\s*"([^"]+)"')
# `Phrase::bare("material-assumption.whole_milk-casein", &sentence)` — a
# key named at the call site whose ENGLISH is data, quoted from a material
# recipe. The source text cannot be read out of the Rust, but the key can,
# and a key this lint cannot see is a key it reports as an orphan while
# leaving the row out of the denominator.
PHRASE_KEY_ONLY = re.compile(r'Phrase::(?:new|bare)\(\s*"([^"]+)"\s*,\s*[^"\s]')
# `Phrase::bare(&format!("unspeciated-acid.{key}"), why)` — a CURATED row
# keyed by its place in a table, the shape `inert-in-solvent` introduced.
# The prefix is a dynamic section like any other, and reading it out of
# the source rather than listing prefixes by hand is what keeps the next
# one from being silently orphaned.
#: A file that writes a locale key at a call site, however `rustfmt` has
#: wrapped it.
COMPOSES = re.compile(
    r'(?:Phrase::(?:new|bare)|locale\s*\.\s*fill)\s*\(\s*"[a-z][\w.-]*"'
)

PHRASE_DYNAMIC = re.compile(
    r'Phrase::(?:new|bare)\(\s*&?\s*format!\s*\(\s*"([\w.-]+)\.\{'
)


def test_module_paths(root: pathlib.Path = ROOT) -> set[pathlib.Path]:
    """Every out-of-line file declared as `#[cfg(test)] mod …;` (with or without `#[path]`).

    Matches `crates/kerotakis-core/tests/phase_typed_withdraw.rs::test_modules` so
    extracting inline `#[cfg(test)] mod tests { … }` into `<module>/tests.rs` does
    not make test fixtures look like production `Phrase` or `NotYetModeled` sites.
    """
    found: set[pathlib.Path] = set()
    for path in sorted(root.glob("crates/*/src/**/*.rs")):
        text = path.read_text(encoding="utf-8")
        parent = path.parent
        stem = path.stem
        children = parent if stem in ("lib", "main", "mod") else parent / stem
        for after in text.split("#[cfg(test)]")[1:]:
            named = None
            for line in (l.strip() for l in after.splitlines()):
                if not line:
                    continue
                if line.startswith('#[path = "') and line.endswith('"]'):
                    named = (parent / line[len('#[path = "'):-2]).resolve()
                elif not line.startswith("#"):
                    if line.endswith(";") and "mod " in line:
                        name = line[:-1].rsplit("mod ", 1)[1].strip()
                        target = named if named is not None else (children / f"{name}.rs").resolve()
                        found.add(target)
                    break
    return found


def notmodeled_sites() -> tuple[int, int, list[str]]:
    """(carrying a Phrase, still a finished sentence, where the rest are).

    Braces are matched rather than regexed: the variant is constructed
    across as many as ten lines and a line-based count would miss most of
    them. Test modules are cut the same way the rest of this lint cuts
    them — nobody reads a fixture on a screen.
    """
    done = todo = 0
    remaining: collections.Counter[str] = collections.Counter()
    test_files = test_module_paths()
    for path in sorted(ROOT.glob("crates/*/src/**/*.rs")):
        # `ops.rs` DEFINES the event and its constructor. The struct
        # literal inside `Event::not_modeled` is the one place that is not
        # a site, and counting it would have the helper report itself as a
        # migrated call site.
        if path.name == "ops.rs" or path.resolve() in test_files:
            continue
        text = without_test_modules(path.read_text(encoding="utf-8"))
        # A CONVERTED site is a call to `Event::not_modeled`, which
        # generates `what` from the recipe. It is no longer a struct
        # literal, so it would otherwise leave the denominator entirely
        # and make the percentage go up by deleting its own numerator.
        done += text.count("Event::not_modeled(")
        i = 0
        while True:
            at = text.find(REFUSAL_EVENT, i)
            if at == -1:
                break
            j, depth = at + len(REFUSAL_EVENT), 1
            while j < len(text) and depth:
                if text[j] == "{":
                    depth += 1
                elif text[j] == "}":
                    depth -= 1
                j += 1
            block, i = text[at:j], j
            # A pattern, not a construction. `Event::NotYetModeled { .. }`
            # in a `matches!` binds fields rather than filling them, and
            # `{ vessel, .. }` in a `retain` looks exactly like a shorthand
            # construction until you notice the rest-pattern.
            if ".." in block:
                continue
            if "vessel:" not in block and "vessel," not in block:
                continue
            if "what:" not in block and "what," not in block:
                continue
            # The last shape a pattern can wear: `Event::NotYetModeled {
            # vessel, what, cause } => …` in `localize_event` names every
            # field and takes no rest-pattern, so it reads as a shorthand
            # construction right up to the fat arrow after it.
            if text[j:].lstrip().startswith("=>"):
                continue
            # A pass-through site — `localize_event` rebuilding the
            # event, `phase_diagnostics` re-emitting one — carries the
            # reason on rather than composing one, and is done when it
            # stops dropping it. `reason: None` is the unconverted state.
            has_field = re.search(r"(?<![A-Za-z0-9_])reason:", block) is not None
            if has_field and "reason: None" not in block:
                done += 1
            else:
                todo += 1
                remaining[str(path.relative_to(ROOT))] += 1
    return done, todo, [f"{n:>4}  {f}" for f, n in remaining.most_common()]


def unwrap(text: str) -> str:
    """A Rust string literal's `\\`-at-end-of-line continuation, undone."""
    return re.sub(r"\\\n\s*", "", text)


def without_test_modules(text: str) -> str:
    """Every `#[cfg(test)]` item removed (inline braced blocks and `;`-terminated declarations).

    Cutting at the FIRST `#[cfg(test)]` is what this file used to do, and
    it is right only for a file whose tests are all at the bottom.
    `kinetics.rs` has a test module at line 1294 and a thousand lines of
    engine after it, so the cut hid `proton_consumption_boundary`
    entirely: its key was reported as an orphan while its row sat outside
    the denominator. A lint that cannot see part of the source is one
    whose percentage means nothing, which is #505's lesson in its
    sharpest form.
    """
    out, i = [], 0
    while True:
        at = text.find("#[cfg(test)]", i)
        if at == -1:
            out.append(text[i:])
            return "".join(out)
        out.append(text[i:at])
        cursor = at + len("#[cfg(test)]")
        while cursor < len(text):
            while cursor < len(text) and text[cursor].isspace():
                cursor += 1
            if text.startswith("#[", cursor):
                end_attr = text.find("]", cursor + 2)
                if end_attr == -1:
                    return "".join(out)
                cursor = end_attr + 1
            else:
                break
        semi = text.find(";", cursor)
        brace = text.find("{", cursor)
        if semi != -1 and (brace == -1 or semi < brace):
            i = semi + 1
            continue
        if brace == -1:
            return "".join(out)
        j, depth = brace + 1, 1
        while j < len(text) and depth:
            if text[j] == "{":
                depth += 1
            elif text[j] == "}":
                depth -= 1
            j += 1
        i = j


def uncommented(text: str) -> str:
    """Whole-line `//` comments dropped.

    A comment sits between `Phrase::new(` and its key often enough —
    saying WHY that key and not another — that a pattern which cannot
    step over one silently loses the call, and a lost call is a row this
    lint then reports as an orphan while dropping it from the
    denominator. Whole lines only: a `//` inside a string literal is not
    at the start of its line, and a comment that is would be.
    """
    return "\n".join(
        line for line in text.splitlines() if not line.lstrip().startswith("//")
    )

# A dotted key named anywhere in the file, which covers the case where the
# key is chosen by a match arm rather than passed literally:
#
#   locale.t(match p.phase { Phase::Gas => "phase.gas", … }, …)
#
# Weaker than "named at a call site", deliberately. The match is the
# clearest way to write a four-way choice, and a lint that is wrong about
# correct code is a lint people stop reading.
MENTIONED = re.compile(r'"([a-z][\w-]*(?:\.[\w -]+)+)"')
PROSE = re.compile(r"[A-Za-z]{3,}\s+[A-Za-z]{2,}")


def load_catalogue(path: pathlib.Path) -> dict[str, str]:
    with path.open("rb") as handle:
        doc = tomllib.load(handle)
    out: dict[str, str] = {}
    for section, body in doc.items():
        if isinstance(body, dict):
            for k, v in body.items():
                if isinstance(v, str):
                    out[f"{section}.{k}"] = v
        elif isinstance(body, str):
            out[section] = body
    return out


def main() -> int:
    src = "\n".join(path.read_text(encoding="utf-8")
                    for path in [*sorted(RENDER.with_suffix("").glob("*.rs")), RENDER])
    # Stop at the test module. Its fixtures and expected strings are prose
    # by every measure this script applies — "Some of the magnesium in v1
    # is used up." — but nobody reads them on a screen, and counting them
    # inflated the remaining work by more than half.
    cut = src.find("\n#[cfg(test)]")
    if cut != -1:
        src = src[:cut]
    used = {m.group(1): m.group(2) for m in CALL.finditer(src)}
    bench = BENCH.read_text(encoding="utf-8")
    bench_cut = bench.find("\n#[cfg(test)]")
    if bench_cut != -1:
        bench = bench[:bench_cut]
    # The GRAMMAR refuses too, and its refusals carry keys as of I18N-13.
    # Reading them only out of `bench.rs` would report every one of them
    # as an orphan the moment the catalogue gained a row for it.
    # The parser and its reverse locale lookups can live in separate modules.
    modules = [SCRIPT, *sorted(SCRIPT.with_suffix("").rglob("*.rs"))]
    grammar = "\n".join(without_test_modules(p.read_text(encoding="utf-8"))
                        for p in modules if p.name != "tests.rs")
    grammar_src = grammar
    # A concentration on `add` is resolved by `solution_stock.rs`, which the
    # grammar calls; its refusals carry keys the same way.
    grammar_src += "\n" + without_test_modules(
        (ROOT / "crates/kerotakis-core/src/solution_stock.rs").read_text(encoding="utf-8")
    )
    refusals = {
        m.group(1): unwrap(m.group(2))
        for m in REFUSAL.finditer(bench + "\n" + grammar_src)
    }
    used.update(refusals)
    # Every `const … : &str = "…"` the workspace declares, so a key named
    # by a constant is still counted where it is used.
    const_keys: dict[str, str] = {}
    for path in sorted(ROOT.glob("crates/*/src/**/*.rs")):
        for m in CONST_KEY.finditer(path.read_text(encoding="utf-8")):
            const_keys[m.group(1)] = m.group(2)
    composed: dict[str, str] = {}
    for path in COMPOSERS:
        text = uncommented(without_test_modules(path.read_text(encoding="utf-8")))
        # A composer file may also ask the catalogue DIRECTLY, the ordinary
        # `locale.t` / `locale.fill` way, when what it builds is a string
        # rather than an event — `particles.rs` draws the census and hands
        # back text. Scanning these files for `Phrase` alone reported six
        # real keys as orphans on 2026-09-18, which is this lint's own
        # denominator failing in the direction #505 failed: a surface
        # invisible to the instrument that counts surfaces.
        for m in CALL.finditer(text):
            composed[m.group(1)] = unwrap(m.group(2))
        for m in PHRASE_CALL.finditer(text):
            composed[m.group(1)] = unwrap(m.group(2))
        for m in PHRASE_KEY_ONLY.finditer(text):
            composed.setdefault(m.group(1), "")
        for m in PHRASE_CONST.finditer(text):
            key = const_keys.get(m.group(1))
            if key:
                composed[key] = unwrap(m.group(2))
    # `phrase.rs` asks for the list grammar and the punctuation the
    # ordinary `locale.t` way — and composes one clause of its own,
    # `look.sentence-join`, which a CALL-only read of this file could not
    # see. A key the lint cannot see is a key outside the denominator.
    phrase_src = uncommented(without_test_modules(PHRASE.read_text(encoding="utf-8")))
    for m in CALL.finditer(phrase_src):
        composed[m.group(1)] = m.group(2)
    for m in PHRASE_CALL.finditer(phrase_src):
        composed[m.group(1)] = unwrap(m.group(2))
    used.update(composed)
    dynamic = {m.group(1) for m in DYNAMIC.finditer(src)}
    # `Slot::Term { section, en }` looks a term up by VALUE under a section
    # chosen at runtime, and the curated solvent verdicts build their key
    # out of the table row they came from. Neither can be named at a call
    # site, which is the same legitimate pattern the glassware and species
    # tables use.
    for path in COMPOSERS + [BENCH, RENDER]:
        text = path.read_text(encoding="utf-8")
        dynamic |= {
            m.group(1) for m in re.finditer(r'Slot::term\(\s*"([\w.-]+)"', text)
        }
        dynamic |= {m.group(1) for m in PHRASE_DYNAMIC.finditer(text)}
        dynamic |= {m.group(1) for m in DYNAMIC.finditer(text)}
    dynamic |= {m.group(1) for m in DYNAMIC.finditer(grammar)}
    dynamic |= {m.group(1) for m in SECTION.finditer(grammar)}
    # A whole section may also be read OUTSIDE the grammar: the registry
    # exporter reads `[material]` and `[material-alias]` at build time to
    # give every bottle the names its language answers to. That file is
    # not prose and is in no list above, so without this every row of
    # those two sections is reported as an orphan — which is the same
    # "I cannot see a file" as #734, one build step further out.
    for extra in sorted(ROOT.glob("crates/kerotakis-registry-export/src/**/*.rs")):
        dynamic |= {m.group(1) for m in SECTION.finditer(extra.read_text(encoding="utf-8"))}
    dynamic |= {m.group(1) for m in SECTION_LITERAL.finditer(grammar)}
    mentioned = {m.group(1) for m in MENTIONED.finditer(src)}
    mentioned |= {m.group(1) for m in MENTIONED.finditer(grammar)}
    # A composer file may choose its key by a match arm too — `particles.rs`
    # picks one of six `census.kind.*` for the word beside each drawn row.
    # Scanning only `render.rs` for that shape reported all six as orphans
    # on 2026-09-18, the same direction this lint's own denominator failed
    # in an hour earlier with `locale.t` in a composer.
    for path in COMPOSERS:
        mentioned |= {
            m.group(1)
            for m in MENTIONED.finditer(uncommented(without_test_modules(path.read_text(encoding="utf-8"))))
        }

    # Everything that looks like prose, minus what already goes through a
    # call. Rough by design: it over-reports rather than under-reports,
    # because a missed line is one nobody knows is English.
    reachable_texts = set(used.values())

    # A literal that is a lookup KEY under a dynamic prefix — the
    # instrument, verb, species and glassware tables build their English
    # name and then ask the catalogue for it by that name.
    for path in CATALOGUES.glob("*.toml"):
        cat = load_catalogue(path)
        for k in cat:
            head, _, tail = k.partition(".")
            if head in dynamic and tail:
                reachable_texts.add(tail)

    # A literal passed to locale.t / locale.fill in any shape — including
    # the ones bound by a `let` first, or chosen by an `if` inside the
    # argument list, which the CALL pattern cannot see.
    for m in re.finditer(r"locale\s*\.\s*(?:t|fill)\s*\(", src):
        depth, i = 1, m.end()
        while i < len(src) and depth:
            if src[i] == "(":
                depth += 1
            elif src[i] == ")":
                depth -= 1
            i += 1
        for lit in re.findall(r'"((?:[^"\\\n]|\\.)*)"', src[m.end():i]):
            reachable_texts.add(lit)
    # And the `let en = if … { "…" } else { "…" };` form, whose strings sit
    # outside the call entirely.
    for m in re.finditer(r"let\s+\w+\s*=\s*if[^;]{0,400}?;", src, re.S):
        if "locale." in src[m.end():m.end() + 200]:
            for lit in re.findall(r'"((?:[^"\\\n]|\\.)*)"', m.group(0)):
                reachable_texts.add(lit)

    def is_comment(at: int) -> bool:
        """Doc comments and attributes are not output."""
        line_start = src.rfind("\n", 0, at) + 1
        return src[line_start:at].lstrip().startswith(("//", "#[", "///"))

    bare = set()
    for m in LITERAL.finditer(src):
        text = m.group(1)
        if text in reachable_texts or not PROSE.search(text):
            continue
        if is_comment(m.start()):
            continue
        bare.add(text)
    # The templates, judged as templates. See `FORMAT_TEMPLATE`.
    for m in FORMAT_TEMPLATE.finditer(src):
        text = m.group(1)
        if text in reachable_texts or LOOKUP_KEY.match(text):
            continue
        if is_comment(m.start()):
            continue
        words = [w for w in WORD.findall(HOLE.sub(" ", text)) if w not in UNITS]
        if words:
            bare.add(text)

    # A key used by two DIFFERENT templates is the worst failure this
    # file can have: not a missing translation but a wrong sentence, since
    # whichever German lands in the catalogue renders for both. Each bulk
    # converter checked its own output for collisions and neither checked
    # the file, so `event.smelled.lv3` was created twice.
    per_key = collections.defaultdict(set)
    for m in CALL.finditer(src):
        per_key[m.group(1)].add(m.group(2))
    for m in REFUSAL.finditer(bench + "\n" + grammar_src):
        per_key[m.group(1)].add(unwrap(m.group(2)))
    # `without_test_modules`, and it is not cosmetic. A `#[cfg(test)]`
    # fixture that reuses a live key with stand-in prose —
    # `Phrase::bare("routing.default-inorganic", "x")` — is invisible to a
    # reader and identical to the real defect from here: one key, two
    # sentences. It cost two CI cycles on 2026-09-18 before anyone looked
    # at which line was being flagged. Test prose reaches nobody, so it
    # has no business in a collision set; the two scans above are already
    # read this way and this one was simply missed.
    for path in COMPOSERS:
        for m in PHRASE_CALL.finditer(without_test_modules(path.read_text(encoding="utf-8"))):
            per_key[m.group(1)].add(unwrap(m.group(2)))
    shared = {k: v for k, v in per_key.items() if len(v) > 1}
    if shared:
        print("KEY USED BY TWO DIFFERENT SENTENCES:")
        for k, texts in sorted(shared.items()):
            print(f"   {k}")
            for x in sorted(texts):
                print(f"      {x[:70]}")

    print(f"{'engine prose in render.rs':<34}")
    print(f"   reachable by a catalogue : {len(used) - len(refusals):>4} keys")
    print(f"   still inside a bare format!: {len(bare):>4} literals")
    print(f"{'bench refusals in bench.rs':<34}")
    print(f"   reachable by a catalogue : {len(refusals):>4} keys")
    print(f"{'sentences the engine composes':<34}")
    print(f"   reachable by a catalogue : {len(composed):>4} keys")
    print(f"   ({', '.join(p.name for p in COMPOSERS)}, phrase.rs)")
    done, todo, where = notmodeled_sites()
    print(f"{'refusals in NotYetModeled.what':<34}")
    print(f"   carrying a Phrase        : {done:>4} sites")
    print(f"   still a finished sentence: {todo:>4} sites")
    for line in where:
        print(f"   {line}")

    problems = len(shared)

    # A file that names locale keys and is not in any list above is read
    # by nothing here, so its keys are counted as ORPHANS — which reads
    # like "the catalogue has dead rows" and means "the lint cannot see a
    # file". That is how `corrosion.rs` and `chart.rs` were reported on
    # 2026-09-25: eleven keys per catalogue, all of them live.
    #
    # The Rust side has had this check since I18N-10
    # (`unknown_composers_are_declared`), and it covers the phrase sites
    # in ONE crate. This is the workspace-wide half, and it is the half
    # that was missing.
    listed = {p.resolve() for p in COMPOSERS + [RENDER, SCRIPT, BENCH]}
    listed.update(p.resolve() for p in RENDER.with_suffix("").glob("*.rs"))
    listed.add((ROOT / "crates/kerotakis-core/src/phrase.rs").resolve())
    undeclared = []
    test_files = test_module_paths()
    for path in sorted(ROOT.glob("crates/*/src/**/*.rs")):
        if path.resolve() in listed or path.resolve() in test_files:
            continue
        text = without_test_modules(path.read_text(encoding="utf-8"))
        # `rustfmt` puts a long key on its own line, so the opener and the
        # quote are not adjacent: `Phrase::new(\n    "corrosion.no-oxygen",`.
        # Matching the literal `Phrase::new("` found nothing and the check
        # silently passed, which is the failure mode it exists to prevent.
        if COMPOSES.search(text):
            undeclared.append(path.relative_to(ROOT))
    for path in undeclared:
        print(f"   UNLISTED: {path} names locale keys but is in no list here")
        problems += 1

    print()
    print(f"{'language':<12} {'translated':>10} {'of':>4} {'reachable':>10}   coverage")
    for path in sorted(CATALOGUES.glob("*.toml")):
        code = path.stem
        cat = load_catalogue(path)
        # A reported percentage is not an acceptance gate: every source key
        # must resolve, including adapter diagnostics outside the core crate.
        missing = sorted(set(used) - set(cat))
        for key in missing:
            print(f"   MISSING: {code}.toml has no translation for '{key}'")
        problems += len(missing)
        hit = sum(1 for k in used if k in cat)
        pct = 100 * hit / len(used) if used else 100.0
        dyn = sum(1 for k in cat if k.split(".")[0] in dynamic)
        arm = sum(1 for k in cat if k not in used and k.split(".")[0] not in dynamic
                  and k in mentioned)
        parts = []
        if dyn:
            parts.append(f"+{dyn} looked up by value")
        if arm:
            parts.append(f"+{arm} chosen by a match arm")
        extra = f"   ({', '.join(parts)})" if parts else ""
        print(f"{code:<12} {hit:>10} {'/':>4} {len(used):>10}   {pct:5.1f}%{extra}")

        # A key in the catalogue that no call site asks for is dead weight,
        # and usually a rename nobody finished.
        for k in sorted(set(cat) - set(used)):
            if k.split(".")[0] in dynamic or k in mentioned:
                continue
            print(f"   ORPHAN: {code}.toml has '{k}', which nothing asks for")
            problems += 1

    if bare:
        print(f"\nnot yet reachable — each needs a locale.t() at its call site:")
        for text in sorted(bare)[:12]:
            print(f"   {text[:76]}")
        if len(bare) > 12:
            print(f"   … and {len(bare) - 12} more")

    if problems:
        print(f"\n{problems} problem(s)")
    return 1 if (problems and "--check" in sys.argv) else 0


if __name__ == "__main__":
    raise SystemExit(main())
