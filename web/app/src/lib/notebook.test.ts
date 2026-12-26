import { afterEach, describe, expect, it } from "vitest";
import { notebookMarkdown } from "./notebook";
import type { FeedEntry } from "./session.svelte";
import { i18n } from "./i18n.svelte";

afterEach(() => i18n.setLocale("en"));

describe("notebook export", () => {
  /**
   * The journal header now shows the session's status notes as icons and
   * keeps them out of the log. The export is the other half of that: a
   * reader who wants to know whether the solver was attached, or whether
   * the bench came back from a save, must still find it written down.
   */
  it("keeps status notes in the export the journal header hides", () => {
    const md = notebookMarkdown([
      { kind: "note", status: "bench-live", text: "The bench is live: states nobody pre-computed are solved." },
      { kind: "note", status: "restored", text: "restored your last session: 4 step(s) restored instantly" },
      { kind: "line", text: "You add water to v1." },
    ]);
    expect(md).toContain("*The bench is live: states nobody pre-computed are solved.*");
    expect(md).toContain("*restored your last session: 4 step(s) restored instantly*");
    expect(md).toContain("You add water to v1.");
  });

  it("renders each entry kind in its Markdown form", () => {
    const feed: FeedEntry[] = [
      { kind: "command", text: "add v1 water 100mL" },
      { kind: "line", text: "You add water to v1." },
      { kind: "note", text: "speaking at lv2" },
      { kind: "user-note", text: "The precipitate settled slowly.", createdAt: "2026-08-27T08:00:00.000Z" },
      { kind: "hazard", severity: "danger", text: "chloramine — do not mix at home" },
      { kind: "error", text: "no such species" },
      {
        kind: "chart",
        text: "titration",
        chart: {
          title: "titration",
          x: { label: "volume", unit: "mL" },
          y: { label: "pH" },
          series: [
            {
              kind: "line",
              name: "pH",
              points: [
                [0, 1],
                [25, 7],
              ],
            },
          ],
          provenance: "PHREEQC",
        },
      },
    ];
    const md = notebookMarkdown(feed, { date: "2026-08-24", register: "lv2" });
    expect(md).toContain("# Kerotakis lab notebook");
    expect(md).toContain("2026-08-24 · register lv2");
    expect(md).toContain("kero> add v1 water 100mL");
    expect(md).toContain("You add water to v1.");
    expect(md).toContain("*speaking at lv2*");
    expect(md).toContain("**my note · 2026-08-27T08:00:00.000Z**");
    expect(md).toContain("The precipitate settled slowly.");
    expect(md).toContain("> **danger** — chloramine");
    expect(md).toContain("> no such species");
    expect(md).toContain("### titration");
    expect(md).toContain("| volume (mL) | pH |");
    expect(md).toContain("| 25 | 7 |");
    expect(md).toContain("*PHREEQC*");
    expect(md).not.toMatch(/\n{3,}/);
  });

  it("preserves engine-localized German evidence in exports", () => {
    i18n.setLocale("de");
    const md = notebookMarkdown([
      { kind: "line", text: "Du gibst Wasser in v1." },
      {
        kind: "chart",
        text: "titration",
        chart: {
          title: "Titration von v1 mit Natriumhydroxid (0.1 M)",
          x: { label: "zugegebenes Titrationsmittel", unit: "mL" },
          y: { label: "pH" },
          series: [{ kind: "line", name: "pH", points: [[0, 1]] }],
          provenance: "Titrationsdiagramm aus engineberechneten pH-Werten",
        },
      },
    ], { register: "lv2" });
    expect(md).toContain("Detailstufe lv2");
    expect(md).toContain("Du gibst Wasser in v1.");
    expect(md).toContain("### Titration von v1 mit Natriumhydroxid (0.1 M)");
    expect(md).toContain("| zugegebenes Titrationsmittel (mL) | pH |");
    expect(md).toContain("*Titrationsdiagramm aus engineberechneten pH-Werten*");
  });
});

it("keeps build identity, bounds and declined routes even without a dataset citation", () => {
  const md = notebookMarkdown([{
    kind: "line", text: "v1: a reading",
    solverProvenance: {
      vessel: 0, headline: null, empty: false, sources: [],
      routes: [{ solver: "test-model", chemistry: true, outcome: "declined", eventCount: 0,
        kind: "computed", reason: "outside the measured range" }],
      validity: [{ note: "room temperature only" }],
      gaps: [{ cause: "model-boundary", what: "rate unavailable" }],
    },
  }], { engine: "1.2 @ abcdef0", packs: ["phase · 2.0"] });
  for (const detail of ["abcdef0", "phase · 2.0", "test-model", "declined", "outside the measured range",
    "room temperature only", "rate unavailable"]) expect(md).toContain(detail);
});
