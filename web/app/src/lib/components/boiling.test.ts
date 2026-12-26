import { render } from "svelte/server";
import { describe, expect, it } from "vitest";
import { profileFor } from "../fx/glassProfile";
import { fillHeight, KINDS } from "../glassware";
import type { SceneVessel } from "../host/EngineHost";
import { effectFromEvent } from "../magnitudes";
import { boilingLayout } from "./boiling";
import Vessel from "./Vessel.svelte";

describe("boiling inside the glass", () => {
  it.each(Object.keys(KINDS))("fits the entire rise and the still bubbles in a %s", (kind) => {
    const geometry = KINDS[kind]!;
    const glass = profileFor(geometry);
    for (const fraction of [.00001, .1, .5, .9, .98, 1]) {
      const depth = fillHeight(geometry, fraction * geometry.fullAtL);
      const surface = glass.floorY - depth;
      for (const strength of [0, 1]) {
        const { bubbles } = boilingLayout(glass, depth, strength);
        expect(bubbles).toHaveLength(strength ? 18 : 4);
        let clearance = Infinity;
        for (const bubble of bubbles) {
          const radius = bubble.r + .2; // include the stroke
          expect(bubble.rise).toBeGreaterThan(0);
          for (let frame = -1; frame <= 100; frame++) {
            const phase = frame < 0 ? bubble.phase : frame / 100;
            const x = bubble.x + bubble.drift * phase;
            const y = bubble.y - bubble.rise * phase;
            clearance = Math.min(clearance, y - radius - surface, glass.floorY - y - radius);
            for (const row of [y - radius, y, y + radius]) {
              clearance = Math.min(clearance, x - radius - glass.left(row), glass.right(row) - x - radius);
            }
          }
        }
        expect(clearance).toBeGreaterThanOrEqual(0);
      }
    }
  });

  it("draws the boiling line across the actual neck of each 245 mL fill", () => {
    const width = (label: string) => {
      const vessel: SceneVessel = {
        id: 2, label, boundary: "open", elapsed_s: 0, mass_g: 245,
        pressure_pa: 101325, temperature_k: 373.15, bubbling: true,
        liquid: { volume_l: .245, srgb: [220, 240, 250], colour_word: "clear", cloudiness: 0, path_length_cm: 4 },
        solids: [], words: "boiling water", badges: [],
      };
      const effects = [effectFromEvent({
        event: "state_changed", from: "liquid", to: "gas", at: 373.15, moles: .5, species: "water",
      })!];
      const html = render(Vessel, { props: { vessel, register: "lv1", effects } }).body;
      expect(html).toMatch(/class="rolling-boil[^"]*" clip-path="url\(#vclip-2\)"/);
      const wave = /class="boil-surface[^"]*" d="([^"]+)"/.exec(html)![1]!;
      const coords = wave.match(/-?[\d.]+/g)!.map(Number);
      const start = coords[0]!, end = coords.at(-2)!;
      const geometry = KINDS[label]!;
      expect(start).toBeGreaterThan(geometry.rimInset);
      expect(end).toBeLessThan(100 - geometry.rimInset);
      return end - start;
    };
    const narrow = width("flask");
    expect(narrow).toBeGreaterThan(11);
    expect(width("wide_flask")).toBeGreaterThan(narrow * 2);
  });
});
