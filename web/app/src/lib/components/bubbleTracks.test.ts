import { render } from "svelte/server";
import { describe, expect, it } from "vitest";
import { fillHeight, KINDS } from "../glassware";
import { profileFor } from "../fx/glassProfile";
import type { SceneVessel } from "../host/EngineHost";
import { bubblePeriodS, type Effect } from "../magnitudes";
import { bubbleTracks, surfacePop } from "./bubbleTracks";
import Vessel from "./Vessel.svelte";

describe("gas crossing a finite liquid column", () => {
  it.each(Object.keys(KINDS))("fits the full film along each segment and splash in a %s", kind => {
    const geometry = KINDS[kind]!;
    const glass = profileFor(geometry);
    expect(bubbleTracks(glass, glass.floorY, glass.floorY, 1, 42)).toEqual([]);
    let clearance = Infinity;
    for (const fraction of [.00001, .1, .5, .9, .98, 1]) {
      const depth = fillHeight(geometry, fraction * geometry.fullAtL);
      const surface = glass.floorY - depth;
      for (const strength of [.1, 1]) {
        const tracks = bubbleTracks(glass, surface, glass.floorY, strength, 42);
        expect(tracks).toHaveLength(42);
        for (const [i, track] of tracks.entries()) {
          const film = track.radius + .155;
          for (let j = 0; j < 4; j++) {
            for (let step = 0; step <= 16; step++) {
              const t = step / 16;
              const x = track.path[j]! * (1 - t) + track.path[j + 1]! * t;
              const y = track.y - track.rise * (j + t) / 4;
              clearance = Math.min(clearance, y - film - surface, glass.floorY - y - film);
              for (const row of [y - film, y, y + film]) {
                clearance = Math.min(clearance, x - film - glass.left(row), glass.right(row) - x - film);
              }
            }
          }
          const pop = surfacePop(glass, surface, track.x, track.radius, strength, i);
          if (pop.height > 0) {
            const r = pop.drop + .25;
            for (let step = 0; step <= 20; step++) {
              const t = step / 20;
              const x = track.x + pop.drift * t;
              const y = surface - pop.height * 4 * t * (1 - t);
              clearance = Math.min(clearance, y - r - glass.rimY, x - r - glass.left(y), glass.right(y) - x - r);
            }
          }
        }
      }
    }
    expect(clearance).toBeGreaterThanOrEqual(0);
  });

  it("uses the body for nucleation even when the surface is at a narrow mouth", () => {
    const width = (kind: string, knot: number) => {
      const geometry = KINDS[kind]!;
      const tracks = bubbleTracks(profileFor(geometry), geometry.rimY, geometry.by, .7, 42);
      const xs = tracks.map(track => track.path[knot]!);
      return Math.max(...xs) - Math.min(...xs);
    };
    expect(width("flask", 0)).toBeGreaterThan(3 * width("flask", 4));
    expect(width("wide_flask", 4)).toBeGreaterThan(2 * width("flask", 4));
    expect(width("beaker", 0)).toBeCloseTo(width("beaker", 4));
  });

  const draw = (volume_l: number, effects: Effect[], foam?: SceneVessel["foam"], solids: SceneVessel["solids"] = []) => {
    const vessel: SceneVessel = {
      id: 2, label: "flask", boundary: "open", elapsed_s: 0, mass_g: 1000 * volume_l,
      pressure_pa: 101325, temperature_k: 298, bubbling: true, foam,
      liquid: { volume_l, srgb: [220, 240, 250], colour_word: "clear", cloudiness: 0, path_length_cm: 4 },
      solids, words: "bubbling", badges: [],
    };
    return render(Vessel, { props: { vessel, register: "lv1", effects } }).body;
  };

  it("raises the sources with the deposit, down to no free liquid at all", () => {
    const solids: SceneVessel["solids"] = [{
      species: "sand", name: "sand", volume_l: .03, moles: 1, srgb: [210, 210, 210],
      colour_word: "white", metallic: false, settled_fraction: 1,
    }];
    const start = (html: string) => Number(/translate\([^ ]+ ([\d.]+)\)" data-bubble-track="0"/.exec(html)?.[1]);
    expect(start(draw(.11, [], null, solids))).toBeLessThan(start(draw(.11, [])) - 10);
    expect(draw(.0001, [], null, solids)).not.toContain("data-bubble-track");
  });

  it("takes longer to surface through a deeper fill and at a slower production rate", () => {
    const cycle = (volume: number, rate: number) => {
      const html = draw(volume, [{ kind: "vent", at: Date.now(), reading: .05,
        gasProduction: { molesPerSecond: rate }, magnitude: 1 }]);
      return Number(/data-bubble-track="0" style="--speed:([\d.]+)s/.exec(html)?.[1]);
    };
    const deep = cycle(.24, .05);
    expect(deep).toBeGreaterThan(cycle(.0001, .05) + .5);
    expect(cycle(.24, .00001)).toBeGreaterThan(deep);
  });

  it("shows bubbles below foam without surface pops, including a full rim", () => {
    const effects = [{ kind: "vent", at: Date.now(), reading: .05, gasProduction: { molesPerSecond: .05 }, magnitude: 1 }];
    expect(draw(.11, effects)).toContain('class="droplet');
    for (const volume of [.11, .25]) {
      const html = draw(volume, effects, { volume_liters: .02, height_cm: 1, trapped_gas_liters: .018,
        overflow_liters: volume === .25 ? .02 : 0, srgb: [240, 240, 240], colour_word: "white" });
      expect(html).toContain('data-bubble-track="0"');
      expect(html).not.toContain("data-surface-track");
      expect(html).not.toContain('class="droplet');
    }
  });

  it("separates the three masks in a shallow fill and preserves the fermentation period", () => {
    const rate = .04 / 3600;
    const html = draw(.0001, [
      { kind: "absorb", at: Date.now(), magnitude: 1, reading: .02 },
      { kind: "ferment", at: Date.now(), magnitude: .8,
        fermentation: { carbonDioxideMoles: .04, seconds: 3600, molesPerSecond: rate,
          sucroseMoles: .02, ethanolMoles: .04, activeYeastGrams: .5 } },
    ]);
    for (const mode of ["gas", "absorb", "ferment"]) {
      expect(html).toContain(`id="v-${mode}-liquid-2"`);
      expect(html).toContain(`clip-path="url(#v-${mode}-liquid-2)"`);
    }
    expect(html).toContain(`--speed:${bubblePeriodS(rate)}s`);
    const heights = [...html.matchAll(/--rise:([\d.]+)px/g)].map(match => Number(match[1]));
    expect(heights.length).toBeGreaterThan(16);
    expect(Math.max(...heights)).toBeLessThan(6);
  });
});
