import { render } from "svelte/server";
import { afterEach, describe, expect, it } from "vitest";
import { i18n } from "../i18n.svelte";
import FoamComparison from "./FoamComparison.svelte";

const foam = { trapped_gas_liters: .31, volume_liters: .35, height_cm: 7.8, overflow_liters: .14 };
const narrow = { id: 1, label: "flask", boundary: "open", foam };
const wide = { ...narrow, id: 4, label: "wide_flask", foam: { ...foam, height_cm: 8.3 } };
const pair = () => render(FoamComparison, { props: { vessels: [narrow, wide] } }).body;

describe("foam comparison on the bench", () => {
  afterEach(() => { i18n.locale = "en"; });

  it("pairs the profile mouth with the standing height and current excess of each vessel", () => {
    const table = pair();
    expect(table).toContain('aria-label="Current foam by vessel"');
    expect(table).toMatch(/scope="row"[^>]*>v2.*?≈ 18 mm.*?7\.8 cm.*?140 mL/s);
    expect(table).toMatch(/scope="row"[^>]*>v5.*?≈ 36 mm.*?8\.3 cm.*?140 mL/s);
    expect(table).not.toContain("350 mL");
  });

  it("omits a lone head, also after its neighbour drains", () => {
    const vessels = [narrow, { ...wide, foam: null }, { ...wide, id: 6, foam: { ...foam, volume_liters: 0 } }];
    expect(render(FoamComparison, { props: { vessels } }).body).not.toContain("<table");
  });

  it("never substitutes a known diameter for a custom label or shows a sealed spill", () => {
    const vessels = [narrow, { ...wide, label: "sample", boundary: "sealed" }];
    const table = render(FoamComparison, { props: { vessels } }).body;
    expect(table).toMatch(/v5.*?—.*?8\.3 cm.*?>0 mL/s);
  });

  it("distinguishes traces from zero in other glassware", () => {
    const vessels = [
      { ...narrow, label: "tube", foam: { ...foam, volume_liters: .0001, height_cm: .04, overflow_liters: 0 } },
      { ...wide, label: "beaker", foam: { ...foam, overflow_liters: .00001 } },
    ];
    const table = render(FoamComparison, { props: { vessels } }).body;
    expect(table).toContain("&lt; 0.1 cm");
    expect(table).toContain(">0 mL");
    expect(table).toContain("&lt; 0.1 mL");
  });

  it.each([["de", "Schaum innen"], ["fr", "Mousse intérieure"]])("localizes headings and readings in %s", (locale, title) => {
    i18n.locale = locale;
    const table = pair();
    expect(table).toContain(title);
    expect(table).toContain("7,8 cm");
  });
});
