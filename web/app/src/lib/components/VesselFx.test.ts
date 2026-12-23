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
