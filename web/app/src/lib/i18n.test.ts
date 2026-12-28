import { readdirSync, readFileSync } from "node:fs";
import { extname, join } from "node:path";
import { afterEach, describe, expect, it } from "vitest";
import { hasGermanTranslation, i18n, t, tEngineList } from "./i18n.svelte";
import {
  CATALOG_LEVELS,
  CATALOG_SOURCES,
  levelLabel,
  runTargetLabel,
  sourceLabel,
  sourceLabelPlural,
  type CatalogRunTarget,
} from "./catalogEntry";
import {
  EXPECTATION_VERBS,
  EXPECTATION_VERBS_WITH,
  parseExpectation,
} from "./expectationLabel";

function sourceFiles(directory: string): string[] {
  return readdirSync(directory, { withFileTypes: true }).flatMap((entry) => {
    const path = join(directory, entry.name);
    if (entry.isDirectory()) return sourceFiles(path);
    if (entry.name.endsWith(".test.ts")) return [];
    return [".svelte", ".ts"].includes(extname(entry.name)) ? [path] : [];
  });
}

describe("i18n", () => {
  afterEach(() => {
    i18n.locale = "en";
  });

  it("translates interface and engine-domain vocabulary into German", () => {
    i18n.locale = "de";
    expect(t("save notes")).toBe("Notizen speichern");
    expect(t("sodium chloride")).toBe("Natriumchlorid");
    expect(t("supply cabinet")).toBe("Materialschrank");
    expect(t("high contrast")).toBe("Hoher Kontrast");
    expect(t("place vessel here")).toBe("Gefäß hier abstellen");
    expect(t("Your saves stay separate.")).toBe("Deine Spielstände bleiben getrennt.");
    expect(t("after one mission")).toBe("nach einer Mission");
    expect(t("mission kit")).toBe("Missionsset");
    expect(t("place on bench")).toBe("auf den Labortisch stellen");
    expect(t("stockroom replenished")).toBe("Materiallager aufgefüllt");
    expect(t("one use left")).toBe("noch 1");
    expect(t("The contaminated sample")).toBe("Die verunreinigte Probe");
    expect(t("open the case file")).toBe("Fallakte öffnen");
    expect(t("investigate")).toBe("untersuchen");
    expect(t("inspect")).toBe("prüfen");
    expect(t("assessed by the solver")).toBe("durch die Simulation bewertet");
    expect(t("solver-assessed outcome")).toBe("durch Simulation bewertetes Ziel");
    expect(t("Observable silver chloride formed")).toBe("Sichtbares Silberchlorid gebildet");
  });

  it("interpolates translated messages", () => {
    i18n.locale = "de";
    expect(t("timeline: step {position} of {total}", { position: 2, total: 5 })).toBe(
      "Zeitleiste: Schritt 2 von 5",
    );
    expect(t("vessel v{vessel} moved to {zone}", { vessel: 2, zone: t("analyse") })).toBe(
      "Gefäß v2 nach Analysieren verschoben",
    );
    expect(t("after {count} missions", { count: 3 })).toBe("nach 3 Missionen");
    // Shortened from "7 Entnahmen übrig": 18 characters did not fit the
    // 4.2rem stock column and rendered as "7 Entnahmen ü…" on a tablet.
    expect(t("{count} uses left", { count: 7 })).toBe("noch 7");
    expect(t("{done} of {total} evidence checks", { done: 1, total: 2 })).toBe("1 von 2 Nachweisprüfungen");
  });

  it("uses the source message as the English catalog", () => {
    i18n.locale = "en";
    expect(t("save notes")).toBe("save notes");
  });

  it("has German entries for every literal UI translation call", () => {
    const missing = new Set<string>();
    for (const path of sourceFiles(join(import.meta.dirname))) {
      // Comments are not call sites. A `t("…")` written in a doc comment
      // to explain what this very test scans for made it fail, reporting
      // an ellipsis as an untranslated string — so strip comments first,
      // or the next person documenting i18n trips the same wire.
      const source = readFileSync(path, "utf8")
        .replace(/\/\*[\s\S]*?\*\//g, "")
        .replace(/(^|[^:])\/\/.*$/gm, "$1");
      for (const match of source.matchAll(/\bt\("([^"]+)"/g)) {
        if (!hasGermanTranslation(match[1]!)) missing.add(match[1]!);
      }
    }
    expect([...missing].sort()).toEqual([]);
  });

  it("does not bypass translation for static accessible copy", () => {
    const untranslated: string[] = [];
    for (const path of sourceFiles(join(import.meta.dirname))) {
      if (!path.endsWith(".svelte")) continue;
      const source = readFileSync(path, "utf8");
      for (const match of source.matchAll(/\b(aria-label|placeholder|title)="([^"]*[A-Za-zÄÖÜäöüß][^"]*)"/g)) {
        untranslated.push(`${path}:${match[1]}=${match[2]}`);
      }
    }
    expect(untranslated).toEqual([]);
  });

  /**
   * The label tables that reach `t()` as a VARIABLE.
   *
   * The literal scan above walks straight past `t(field.label)`,
   * `t(meta.label)` and `t(vessel.boundary)`, so every one of these tables
   * could — and did — ship a string the dictionary had never heard of. The
   * German build then rendered the English source, or worse the engine's
   * raw wire tag: "pressure_controlled" reached a badge, and "flame power",
   * "air collar" and "exposure" reached the apparatus panel.
   *
   * Each case reads the table out of its own source rather than importing
   * it, because most of them live inside a component and are not exported;
   * each also asserts the table was actually found, so a rename turns this
   * into a failure rather than into a vacuous pass.
   */
  describe("label tables that reach t() as a variable", () => {
    const read = (relative: string): string =>
      readFileSync(join(import.meta.dirname, relative), "utf8");

    /** Authored prose fields. `equation` is deliberately excluded: a formula
     *  is the same in every language and must not be sent to a translator. */
    const authored = (source: string): string[] =>
      [...source.matchAll(/\b(?:label|title|blurb):\s*"((?:[^"\\]|\\.)*)"/g)].map((m) => m[1]!);

    const untranslated = (strings: string[]): string[] =>
      [...new Set(strings.filter((s) => s && !hasGermanTranslation(s)))].sort();

    it("every apparatus spec string has German — these reach t() as t(f.label)", () => {
      const strings = authored(read("apparatus.ts"));
      expect(strings.length).toBeGreaterThan(40);
      expect(untranslated(strings)).toEqual([]);
    });

    it("every measurement label has German", () => {
      const source = read("components/ReadingInset.svelte");
      const table = /const READING_LABELS[^=]*=\s*\{([^}]*)\}/.exec(source);
      expect(table).not.toBeNull();
      const strings = [...table![1]!.matchAll(/:\s*"([^"]+)"/g)].map((m) => m[1]!);
      expect(strings.length).toBe(5);
      expect(untranslated(strings)).toEqual([]);
    });

    it("every deployed-apparatus tool name has German", () => {
      const table = /const toolNames[^=]*=\s*\{([^}]*)\}/.exec(read("components/DeployedApparatus.svelte"));
      expect(table).not.toBeNull();
      const names = [...table![1]!.matchAll(/"([^"]+)"/g)].map((m) => m[1]!);
      expect(names.length).toBeGreaterThan(10);
      expect(untranslated(names)).toEqual([]);
    });

    it("the vessel measurements show localised boundary labels", () => {
      const source = read("components/ReadingInset.svelte");
      const table = /const BOUNDARY_LABELS[^=]*=\s*\{([^}]*)\}/.exec(source);
      expect(table).not.toBeNull();
      const labels = [...table![1]!.matchAll(/:\s*"([^"]+)"/g)].map((m) => m[1]!);
      expect(labels.length).toBe(3);
      expect(untranslated(labels)).toEqual([]);
      // The wire tag itself must never be handed to the dictionary: t() falls
      // back to its key, so `t(vessel.boundary)` renders "pressure_controlled".
      expect(source).not.toContain("t(vessel.boundary)");
    });

    /**
     * GUI-124: the verdict list under a finished catalogue run.
     *
     * Its rows are not authored in this repo's TypeScript at all — they are
     * wire tokens out of `codex/*.toml`, `added:phenolphthalein` and
     * `gas_evolved:CO2`, which the panel used to hand to `t()` whole. No
     * bundle has ever carried a key of that shape, so every row rendered in
     * English no matter how complete the translation was.
     *
     * So the gate reads the CATALOGUE rather than the tables: the tables
     * are only right for as long as they cover what the data says, and the
     * failure mode this replaces is a codex author adding one more verb
     * that nobody translates.
     */
    describe("the catalogue's own expectation tokens", () => {
      const tokens = (() => {
        const dir = join(import.meta.dirname, "../../../../codex");
        const found = new Set<string>();
        for (const file of readdirSync(dir).filter((f) => f.endsWith(".toml"))) {
          const source = readFileSync(join(dir, file), "utf8");
          for (const list of source.matchAll(/\b(?:events|forbidden) = \[([^\]]*)\]/g)) {
            for (const item of list[1]!.matchAll(/"([^"]+)"/g)) found.add(item[1]!);
          }
        }
        return [...found].sort();
      })();

      it("finds the tokens at all, so nothing below is vacuous", () => {
        expect(tokens.length).toBeGreaterThan(50);
      });

      it("every verb is one the label tables name", () => {
        const unknown = [...new Set(tokens.map((token) => parseExpectation(token).verb))]
          .filter((verb) => !(verb in EXPECTATION_VERBS) && !(verb in EXPECTATION_VERBS_WITH))
          .sort();
        expect(unknown).toEqual([]);
      });

      it("every verb the tables name has German", () => {
        const phrases = [
          ...Object.values(EXPECTATION_VERBS),
          ...Object.values(EXPECTATION_VERBS_WITH),
        ];
        expect(untranslated(phrases)).toEqual([]);
      });

      it("every operand that is a NAME has German", () => {
        // A formula is excluded on purpose and not by omission: `NaCl` and
        // `CO2` are the same in every language, and sending them to a
        // translator is how a bundle acquires a German "NaCl" that is
        // simply "NaCl" and one day is not.
        const names = tokens
          .map((token) => parseExpectation(token).what)
          .filter((what): what is string => what !== null)
          .filter((what) => !/^[A-Z][A-Za-z0-9()·]*$/.test(what))
          .map((what) => what.replace(/[_-]/g, " "));
        expect(names.length).toBeGreaterThan(5);
        expect(untranslated(names)).toEqual([]);
      });
    });

    /**
     * The smell that both GUI-124 and the `limewater` collision left
     * behind, made checkable.
     *
     * 248 `t()` call sites take a VARIABLE rather than a literal, which
     * is far too many to enumerate — but the dangerous ones all share a
     * signature: they hand the dictionary a WIRE TOKEN. When that
     * happens somebody eventually translates the token, and the
     * translation lands in the bundle looking like any other key.
     *
     * So the bundle is asked instead of the call sites. The two sections
     * mean different things and that is what makes this decidable:
     * `terms` is the ENGINE's vocabulary, keyed by the engine's own
     * identifiers — `ethyl_acetate`, `naked_egg`, `water_reactive` are
     * registry `canonical_key`s and belong there. `messages` is the
     * INTERFACE's own English. A snake_case key in `messages` is
     * therefore a wire token that reached `t()` and got translated
     * instead of being given a name.
     *
     * It found five: `glowing_splint` and `damp_litmus`, the gas-test
     * tokens behind the `limewater` collision, and `naked_egg`,
     * `cut_apple` and `fatty_soap`, which were engine vocabulary filed
     * in the wrong section.
     */
    it("no interface message is keyed by a wire token", () => {
      const bundle = JSON.parse(readFileSync(
        join(import.meta.dirname, "../locales/de.json"), "utf8",
      ));
      const tokens = Object.keys(bundle.messages)
        .filter((key) => /^[a-z0-9]+(_[a-z0-9]+)+$/.test(key)).sort();
      expect(tokens).toEqual([]);
    });

    it("every capability support level and row kind has German", () => {
      // The explorer's own `BAND_LABELS` table is gone: GUI-105 folded the
      // corpus questions into the one catalogue index, so a question's
      // band is read as a LEARNING LEVEL through `CORPUS_BANDS` and shown
      // with the same three words every other row uses. One vocabulary,
      // therefore one place to translate — `capabilityFacets.test.ts`
      // pins that the corpus's own bands and reason codes are covered.
      expect(untranslated(["computed", "curated", "qualitative", "boundary", "missing"])).toEqual([]);
      expect(untranslated(CATALOG_LEVELS.map(levelLabel))).toEqual([]);
      expect(untranslated([...CATALOG_SOURCES.map(sourceLabel), ...CATALOG_SOURCES.map(sourceLabelPlural)])).toEqual([]);
      expect(untranslated(["at any level"])).toEqual([]);
      // Every primary action a row can offer, including the two that are
      // not buttons — a label with no German is a German card in English.
      const targets: CatalogRunTarget[] = [
        { kind: "lesson", file: "x.lab" },
        { kind: "quest", id: "q" },
        { kind: "sandbox" },
        { kind: "question" },
        { kind: "unanswered" },
        { kind: "boundary" },
      ];
      expect(untranslated(targets.flatMap((target) => [
        runTargetLabel(target, false),
        runTargetLabel(target, true),
      ]))).toEqual([]);
    });
  });

  it("has German display names for every registry material", () => {
    const registry = JSON.parse(readFileSync(
      join(import.meta.dirname, "../../../../data/registry/registry-source-v1.json"),
      "utf8",
    ));
    const names = new Set<string>();
    const collect = (value: unknown): void => {
      if (Array.isArray(value)) {
        value.forEach(collect);
      } else if (value && typeof value === "object") {
        const record = value as Record<string, unknown>;
        if (typeof record.name === "string") names.add(record.name);
        Object.values(record).forEach(collect);
      }
    };
    collect(registry);
    expect([...names].filter((name) => !hasGermanTranslation(name)).sort()).toEqual([]);
  });

  it("picks length-aligned locale siblings in tEngineList and falls back to English", () => {
    const model = {
      explains: ["Acid + base neutralises", "Salt remains dissolved"],
      explains_de: ["Säure + Base neutralisiert", "Salz bleibt gelöst"],
      explains_fr: ["Acide + base se neutralisent", "Le sel reste dissous"],
      fails_at: ["Concentrated non-ideal brine", "Non-aqueous solvents"],
      fails_at_fr: ["Saumure concentrée non idéale"],
    };
    i18n.locale = "en";
    expect(tEngineList(model, "explains")).toEqual(model.explains);
    i18n.locale = "de";
    expect(tEngineList(model, "explains")).toEqual(model.explains_de);
    i18n.locale = "fr";
    expect(tEngineList(model, "explains")).toEqual(model.explains_fr);
    // Mismatched sibling array length falls back safely to English.
    expect(tEngineList(model, "fails_at")).toEqual(model.fails_at);
  });
});
