import { afterEach, describe, expect, it } from "vitest";
import { render } from "svelte/server";
import LatestResultCard from "./LatestResultCard.svelte";
import { i18n } from "../i18n.svelte";
import type { ResultSummary } from "../resultSummary";

/**
 * What the card shows, and what it stopped showing.
 *
 * Owner, from the German deploy: "it makes no sense to have the img save
 * for each measurement explicitly. we can have it generally at will and
 * save much space. also it shows redundantly the values."
 */
const precipitation: ResultSummary = {
  event: "precipitated",
  kind: "precipitation",
  reactionClass: "precipitation",
  vessel: 0,
  equation: "Ag⁺ + Cl⁻ → AgCl",
  reactants: ["Ag⁺", "Cl⁻"],
  observation: "a white solid forms",
  quantities: [{ label: "amount", value: 0.01, unit: "mol" }],
  provenance: "phreeqc · PHREEQC · wateq4f.dat",
};

const draw = (result: ResultSummary = precipitation): string =>
  render(LatestResultCard, { props: { result, onclose: () => {} } }).body;

afterEach(() => i18n.setLocale("en"));

describe("the result card's chrome", () => {
  it("hangs the export off one icon instead of two buttons in the body", () => {
    const card = draw();
    expect(card).toContain('class="icon-export');
    expect(card).toContain('aria-expanded="false"');
    // Closed, the menu is not in the card at all — so the two labels that
    // used to sit under every result are gone from the default view.
    expect(card).not.toContain("save SVG");
    expect(card).not.toContain("save PNG");
    expect(card).not.toContain("share-actions");
  });

  it("keeps the provenance sentence off the card and on the claim it backs", () => {
    const card = draw();
    expect(card).toContain('title="phreeqc · PHREEQC · wateq4f.dat"');
    expect(card).not.toContain('class="provenance');
  });

  it("still shows what the step actually computed", () => {
    const card = draw();
    for (const expected of ["Ag⁺ + Cl⁻ → AgCl", "a white solid forms", "0.01", "mol"]) {
      expect(card).toContain(expected);
    }
  });

  /**
   * GUI-120 — what the compact header keeps.
   *
   * This file renders through `svelte/server`, so it can say what is in
   * the markup and nothing about how tall it is. The height is asserted
   * where it can be measured, in `tools/test-ux-quality.mjs`; what
   * belongs here is that removing the visible eyebrow did not remove the
   * card's name, its vessel, or the reader's answer to "what happened".
   */
  it("keeps the card's own name for a screen reader after dropping the eyebrow", () => {
    const card = draw();
    expect(card).toContain('class="sr-only');
    expect(card).toContain("latest computed result");
    // The eyebrow is no longer a visible line stacked over the name.
    expect(card).not.toContain("· v1");
    expect(card).toContain(">v1<");
  });

  it("still names the operation, which is the whole point of the header", () => {
    expect(draw()).toContain("precipitation");
    expect(draw({ ...precipitation, reactionClass: undefined, kind: "stirring" }))
      .toContain("stirring");
  });

  it("names the export in German", () => {
    i18n.setLocale("de");
    expect(draw()).toContain("Ergebniskarte exportieren");
  });
});
