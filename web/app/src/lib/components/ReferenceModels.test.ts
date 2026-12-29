import { render } from "svelte/server";
import { afterEach, expect, it } from "vitest";
import { i18n } from "../i18n.svelte";
import ReferenceModels from "./ReferenceModels.svelte";

afterEach(() => { i18n.locale = "en"; });
it("offers the current vessel temperature only within the study window", () => {
  const view = (temperatureK: number) => render(ReferenceModels, {props:{temperatureK}}).body;
  expect(view(298.15)).toMatch(/<button[^>]*disabled/);
  expect(view(328)).not.toMatch(/<button[^>]*disabled/);
  expect(view(328)).toContain("14.38%");
});
it("renders every source and calibration in each shipped language", () => {
  for (const locale of ["en", "de", "fr"]) {
    i18n.locale = locale;
    for (const initial of ["zinc","aluminium","acid","foam"] as const) {
      const html = render(ReferenceModels, {props:{initial}}).body;
      expect(html).toContain("https://doi.org/10.");
      expect(html).not.toMatch(/NaN|Infinity|undefined/);
      expect(html).toContain("<polyline");
      if (locale !== "en") expect(html).not.toContain("Published measurements");
    }
  }
});
