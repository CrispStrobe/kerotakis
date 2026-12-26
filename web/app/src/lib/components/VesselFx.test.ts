import { describe, expect, it } from "vitest";
import { render } from "svelte/server";
import type { SceneVessel } from "../host/EngineHost";
import type { Effect } from "../magnitudes";
import Vessel from "./Vessel.svelte";

const vessel: SceneVessel = {
  id: 0,
  label: "beaker",
  liquid: { volume_l: 0.25, srgb: [180, 210, 240], colour_word: "blue", cloudiness: 0, path_length_cm: 4 },
  solids: [],
  bubbling: true,
  foam: { trapped_gas_liters: 0.06, volume_liters: 0.08, height_cm: 4, overflow_liters: 0, srgb: [245, 245, 245], colour_word: "white" },
  boundary: "open",
  temperature_k: 298.15,
  pressure_pa: 101325,
  elapsed_s: 0,
  mass_g: 250,
  words: "a foaming beaker",
  badges: [],
};
const draw = (over: Partial<SceneVessel> = {}, effects: Effect[] = []): string =>
  render(Vessel, { props: { vessel: { ...vessel, ...over }, register: "lv2", effects } }).body;
const number = (html: string, name: string): number =>
  Number(new RegExp(`${name}="([^"]*)"`).exec(html)?.[1] ?? NaN);

describe("the animated layer over the vessel (GUI-134)", () => {
  it("starts as the SVG: nothing is hidden before the live layer has painted", () => {
    const html = draw();
    expect(html).toContain('data-visual-backend="svg"');
    expect(html).toContain("foam-fill");
    expect(html).not.toMatch(/class="[^"]*\bfx-(foam|gas|vapour|grains|flame|burst)\b/);
  });

  it("publishes what it was told, and more foam is a larger number", () => {
    const foam = (volume_liters: number, overflow_liters = 0) =>
      draw({ foam: { ...vessel.foam!, volume_liters, overflow_liters } });
    expect(number(foam(0.08), "data-foam-inside-area")).toBeGreaterThan(number(foam(0.03), "data-foam-inside-area"));
    expect(number(foam(0.08), "data-foam-spill-area")).toBe(0);
    expect(number(foam(1, 0.8), "data-foam-spill-area")).toBeGreaterThan(number(foam(1, 0.1), "data-foam-spill-area"));
  });

  it("publishes the engine's gas rate as a cadence", () => {
    const vent = (molesPerSecond: number): Effect[] =>
      [{ kind: "vent", at: Date.now(), magnitude: 0.5, gasProduction: { molesPerSecond } }];
    const slow = number(draw({}, vent(1e-5)), "data-gas-bubbles-per-second");
    const fast = number(draw({}, vent(1e-3)), "data-gas-bubbles-per-second");
    expect(fast).toBeGreaterThan(slow);
  });

  it("a still vessel asks for nothing", () => {
    const html = draw({ bubbling: false, foam: undefined });
    expect(html).not.toContain("data-foam-inside-area");
    expect(html).not.toContain("data-flame-height");
  });
});

describe("one outlet for the static and moving pictures", () => {
  const view = (label: string, boundary = "open", seconds = 1) => draw({
    label, boundary,
    liquid: { ...vessel.liquid!, volume_l: 0.11 },
    foam: { ...vessel.foam!, volume_liters: 1.03, overflow_liters: 0.89 },
  }, [{ kind: "vent", reading: 0.04, at: Date.now(), magnitude: 1,
    gasProduction: { molesPerSecond: 0.04 / seconds } },
    { kind: "foam", at: Date.now(), magnitude: 1,
      foamPulse: { addedLiters: .89, productionSeconds: seconds } }]);

  it("same excess, smaller exit area, faster and higher crest", () => {
    const narrow = view("flask");
    const wide = view("wide_flask");
    expect(number(narrow, "data-mouth-mm")).toBeLessThan(number(wide, "data-mouth-mm"));
    expect(number(narrow, "data-foam-spill-area")).toBe(number(wide, "data-foam-spill-area"));
    for (const attribute of ["data-foam-exit-speed", "data-foam-crest"]) {
      expect(number(narrow, attribute)).toBeGreaterThan(number(wide, attribute));
      expect(number(narrow, attribute)).toBeGreaterThan(number(view("flask", "open", 60), attribute));
    }
  });

  it("uses the same pulse after the gas marks expire and on replay", () => {
    const head = { label: "wide_flask", foam: { ...vessel.foam!, volume_liters: 1.03, overflow_liters: .89 } };
    const effect = { kind: "foam", at: Date.now(), magnitude: 1,
      foamPulse: { addedLiters: .4, gasMs: 4400, productionSeconds: 2 } };
    const alone = draw(head, [effect]);
    const withGas = draw(head, [effect, { kind: "vent", at: Date.now(), reading: .04,
      magnitude: 1, durationMs: 4400, gasProduction: { molesPerSecond: .02 } }]);
    const replay = draw(head, [{ ...effect, foamReplay: 1 }]);
    for (const attr of ["data-foam-exit-speed", "data-foam-crest"]) {
      expect(number(alone, attr)).toBeGreaterThan(0);
      expect(number(withGas, attr)).toBe(number(alone, attr));
      expect(number(replay, attr)).toBe(number(alone, attr));
    }
    expect(number(alone, "data-foam-exit-speed")).toBeLessThan(number(view("wide_flask", "open", 2), "data-foam-exit-speed"));
  });

  it("keeps the previous film while the new pulse runs to the bench, even on replay", () => {
    const head = { label: "flask", foam: { ...vessel.foam!, volume_liters: 1.03, overflow_liters: .89 } };
    const effect = (previous: number, foamReplay?: number): Effect => ({
      kind: "foam", at: Date.now(), magnitude: 1,
      foamPulse: { addedLiters: .89 - previous }, foamReplay,
    });
    const starts = (html: string) => [...html.matchAll(/--pool-start:([.\d]+)/g)].map(m => Number(m[1]));
    for (const replay of [undefined, 7]) {
      const partial = draw(head, [effect(.001, replay)]);
      expect((partial.match(/class="foam-standing/g) ?? [])).toHaveLength(2);
      expect(starts(partial)).toEqual([0, 0]);
      expect(partial).toContain('clip-path="url(#vbench-0)"');
      expect(partial).toMatch(/id="vbench-0"[^>]*>\s*<rect x="-50" y="-62" width="200" height="191.5"/);
      const more = starts(draw(head, [effect(.4, replay)]));
      expect(more).toHaveLength(2);
      expect(more.every(s => s > 0 && s < 1)).toBe(true);
    }
    expect(draw(head)).not.toContain('class="foam-standing');
  });

  it("restores standing foam and draws drainage without a fresh eruption", () => {
    const head = { foam: { ...vessel.foam!, volume_liters: .6, overflow_liters: .3 } };
    for (const html of [draw(head), draw(head, [
      { kind: "foam", at: Date.now(), magnitude: 1, foamPulse: { addedLiters: 0 } },
      { kind: "vent", at: Date.now(), magnitude: 1, reading: .04, gasProduction: { molesPerSecond: .04 } },
    ])]) {
      expect(number(html, "data-foam-spill-area")).toBeGreaterThan(0);
      expect(number(html, "data-foam-exit-speed")).toBe(0);
      expect(number(html, "data-foam-crest")).toBe(0);
      expect(html).not.toContain('class="foam-plume');
      expect(html).not.toContain("<animateMotion");
    }
  });

  it.each(["sealed", "pressure_controlled", "swept"])("contains even old overflow reports under %s", boundary => {
    const html = view("flask", boundary);
    expect(number(html, "data-foam-spill-area")).toBe(0);
    expect(number(html, "data-foam-exit-speed")).toBe(0);
    expect(html).not.toContain("foam-overflow");
  });
});

describe("shared vapour direction at the outlet", () => {
  const view = (temperature_k: number, boundary = "open") => draw({
    label: "flask", boundary, temperature_k, foam: undefined, bubbling: false,
  }, [{ kind: "sublimate", at: Date.now(), reading: .1, unit: "mol", magnitude: .5 }]);

  it("shows cold fog falling on both sides and warm wisps rising", () => {
    expect(view(257)).toContain('data-vapour-path="overflow"');
    expect(view(310)).toContain('data-vapour-path="rise"');
    expect(view(257)).not.toContain('NaN');
    for (const boundary of ["sealed", "pressure_controlled", "swept"]) {
      expect(view(257, boundary)).not.toContain("data-vapour-path");
      expect(view(257, boundary)).not.toContain("data-vapour-puffs-per-second");
    }
  });
});
