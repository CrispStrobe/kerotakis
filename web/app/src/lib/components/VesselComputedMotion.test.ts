import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import { render } from "svelte/server";
import type { SceneVessel } from "../host/EngineHost";
import { effectFromEvent, effectWindowMs, type Effect } from "../magnitudes";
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

function draw(effects: Effect[]): string {
  return render(Vessel, { props: { vessel, register: "lv2", effects } }).body;
}

describe("computed gas and foam motion", () => {
  it("scales exterior dew from the film estimate and keeps it distinct from condensed vapour", () => {
    const cold = (temperature_k: number) => render(Vessel, { props: {
      vessel: { ...vessel, temperature_k }, register: "lv1", effects: [],
    } }).body;
    const count = (html: string) => (html.match(/class="condensation-drop/g) ?? []).length;
    expect(count(cold(295))).toBe(0);
    expect(count(cold(280))).toBeGreaterThan(0);
    expect(count(cold(274))).toBeGreaterThan(count(cold(280)));
    expect(cold(274)).not.toContain('data-condensed-moles');
    const condensation = (moles: number) => draw([effectFromEvent({
      event: "state_changed", from: "gas", to: "liquid", at: 373.15, moles, species: "water_vapor",
    })!]);
    expect(condensation(0)).not.toContain('data-condensed-moles');
    expect(condensation(.2)).toContain('data-condensed-moles="0.2"');
    expect(count(condensation(.2))).toBeGreaterThan(count(condensation(.02)));
  });

  it("scales the boil with the reported vapour and keeps it inside sealed glass", () => {
    const boil = effectFromEvent({
      event: "state_changed", from: "liquid", to: "gas", at: 373.15, moles: .2, species: "water",
    })!;
    const boiling = (boundary: string, effects: Effect[]) => render(Vessel, { props: {
      vessel: { ...vessel, temperature_k: 373.15, boiling_point_k: 373.15, boundary },
      register: "lv1", effects,
    } }).body;
    const dryReading = boiling("open", [effectFromEvent({ event: "gas_evolved", moles: .3, species: "O2" })!]);
    expect(dryReading).not.toContain('class="rolling-boil');
    expect(dryReading).not.toContain('class="steam-plume');
    const open = boiling("open", [boil]);
    const sealed = boiling("sealed", [boil]);
    expect(open).toContain('class="steam-plume');
    expect(sealed).toContain('class="rolling-boil');
    expect(sealed).toContain('data-vapour-moles="2.000e-1"');
    expect(sealed).not.toContain('class="steam-plume');
  });

  it("draws the reported temperatures and sweeps in opposite directions without inventing phase changes", () => {
    const heat = draw([effectFromEvent({ event: "temperature_changed", from: 294, to: 312 })!]);
    const cool = draw([
      effectFromEvent({ event: "temperature_changed", from: 312, to: 294 })!,
      effectFromEvent({ event: "energy_transferred", heating: false, requested_j: 9000, delivered_j: 9000 })!,
    ]);
    expect(heat).toContain('data-from-k="294" data-to-k="312" data-delta-k="18"');
    expect(heat).toMatch(/--thermal-travel:-[\d.]+px/);
    expect(heat).not.toContain('class="heater"');
    expect(cool).toContain('data-from-k="312" data-to-k="294" data-delta-k="-18"');
    expect(cool).toMatch(/--thermal-travel:[\d.]+px/);
    expect(cool).not.toContain('class="frost"');
    expect(draw([effectFromEvent({ event: "temperature_changed", from: 300, to: 300.01 })!]))
      .not.toContain('class="temperature-motion');
  });

  it("exposes the engine gas rate alongside the illustrated bubbles", () => {
    const html = draw([{
      kind: "vent", at: Date.now(), magnitude: 0.5, reading: 4.1e-5,
      gasProduction: { molesPerSecond: 4.1e-5 },
    }]);
    expect(html).toContain('data-gas-rate-mol-s="4.100e-5"');
    expect(html).toContain('data-bubble-period-s="1.00"');
    expect(html).toContain("mol per second");
  });

  it("exposes the engine foam half-life while the scene supplies the drawn height", () => {
    const html = draw([{
      kind: "foam", at: Date.now(), durationMs: 12_000, magnitude: 0.5,
      foam: { halfLifeSeconds: 12 },
    }]);
    expect(html).toContain('data-foam-half-life-s="12.00"');
    expect(html).toContain('data-foam-height-cm="4"');
    expect(html).toContain("half-life 12.0 s");
  });

  it("makes the three peroxide vessels distinguishable and keeps the final gas event's rate", () => {
    const peroxide = (moles: number, rate?: number) => {
      const reports = rate === undefined ? [] : [effectFromEvent({
        event: "gas_produced", species: "O2", moles, rate_moles_per_second: rate,
      })!];
      reports.push(effectFromEvent({ event: "gas_evolved", species: "O2", moles })!);
      return render(Vessel, { props: {
        vessel: { ...vessel, liquid: { ...vessel.liquid!, volume_l: 0.103 },
          foam: null, bubbling: rate !== undefined },
        register: "lv1", effects: reports,
      } }).body;
    };
    const calm = peroxide(4.062e-7);
    const fizz = peroxide(8.76e-4, 8.76e-4);
    const vigorous = peroxide(0.05, 0.05);
    const count = (html: string) => Number(/data-bubble-count="(\d+)"/.exec(html)?.[1]);
    expect(calm).not.toContain('class="gas-production');
    expect(count(fizz)).toBeGreaterThanOrEqual(5);
    expect(count(vigorous)).toBeGreaterThan(count(fizz) * 2);
    expect(fizz).toContain('data-gas-rate-mol-s="8.760e-4"');
    expect(vigorous).toContain('data-gas-rate-mol-s="5.000e-2"');
    expect(fizz).not.toContain('class="droplet');
    expect(vigorous).toContain('class="droplet');
    expect(vigorous).toContain('id="v-gas-liquid-0"');
    expect(vigorous).not.toContain('class="foam-state');
    expect(vigorous).not.toContain('class="vent');
    const track = (marker: string) => vigorous.match(new RegExp(
      `transform="translate\\(([^ ]+) [^"]+\\)" data-${marker}-track="0" style="([^"]+)"`,
    ))?.slice(1);
    expect(track("bubble")).toHaveLength(2);
    expect(track("surface")).toEqual(track("bubble"));
  });

  it("does not give a new unrated release another species' earlier rate", () => {
    const timed = effectFromEvent({ event: "gas_produced", species: "O2", moles: 0.01, rate_moles_per_second: 0.001 })!;
    const unrated = effectFromEvent({ event: "gas_evolved", species: "CO2", moles: 0.01 })!;
    expect(draw([timed, unrated])).not.toContain("data-gas-rate-mol-s");
  });

  it("keeps a shallow sealed reaction in the liquid even during a vigorous release", () => {
    const gas = effectFromEvent({ event: "gas_contained", species: "O2", moles: 0.05 })!;
    const html = render(Vessel, { props: {
      vessel: { ...vessel, liquid: { ...vessel.liquid!, volume_l: 0.002 }, boundary: "sealed", foam: null },
      register: "lv1", effects: [gas],
    } }).body;
    expect(html).toContain('id="v-gas-liquid-0"');
    expect(html).toContain("data-effervescence");
    const rises = [...html.matchAll(/--rise:([\d.]+)px/g)].map((match) => Number(match[1]));
    expect(rises.length).toBeGreaterThan(10);
    expect(Math.max(...rises)).toBeLessThan(6);
    expect(html).not.toContain('class="droplet');
    expect(html).not.toContain('class="vent');
  });

  /**
   * GUI-128. The foam head was a coloured rectangle with 5-16 cells on a
   * modulo lattice: every foam in the app had the same bubbles in the
   * same places, in rows, and none of them moved. Three things are read
   * off the engine now, and each is asserted against the value it is read
   * from rather than against a number written down here twice.
   */
  describe("the foam head is drawn from the foam", () => {
    const withFoam = (volumeLiters: number, halfLifeSeconds?: number): string =>
      render(Vessel, {
        props: {
          vessel: { ...vessel, foam: { ...vessel.foam!, volume_liters: volumeLiters } },
          register: "lv2",
          effects: halfLifeSeconds === undefined ? [] : [{
            kind: "foam", at: Date.now(), durationMs: 12_000, magnitude: 0.5,
            foam: { halfLifeSeconds },
          }],
        },
      }).body;

    const cells = (html: string): number => (html.match(/class="foam-cell/g) ?? []).length;

    it("puts more bubbles in more foam", () => {
      const thin = cells(withFoam(0.01));
      const thick = cells(withFoam(0.6));
      expect(thin).toBeGreaterThan(0);
      expect(thick).toBeGreaterThan(thin);
    });

    it("breaks the top edge with a crown rather than ruling a line across it", () => {
      expect(withFoam(0.08)).toContain('class="foam-cell crown');
    });

    it("churns at the engine's own half-life, not at a rate of its own", () => {
      // A head that halves in 1.2 s boils; one that halves in 30 s is
      // nearly still.
      const fast = /--pop-period:([\d.]+)s/.exec(withFoam(0.08, 1.2))?.[1];
      const slow = /--pop-period:([\d.]+)s/.exec(withFoam(0.08, 30))?.[1];
      expect(Number(fast)).toBeGreaterThan(0);
      expect(Number(slow)).toBeGreaterThan(Number(fast));
    });

    it("scatters the bubbles instead of ruling them into rows", () => {
      // The lattice put every cell at `(i * 17) % width`, so the same
      // handful of x positions repeated. A scatter has many.
      const xs = [...withFoam(0.6).matchAll(/class="foam-cell[^"]*"[^>]*?cx="([\d.]+)"/g)]
        .map((m) => m[1]);
      expect(xs.length).toBeGreaterThan(10);
      expect(new Set(xs).size).toBeGreaterThan(xs.length * 0.7);
    });

    it("fills the head rather than ruling a diagonal through it", () => {
      // Caught in a photograph, not in a test. The first draft salted ONE
      // golden-ratio sequence with an additive offset per axis — and an
      // additive offset of a sequence is the same sequence, so x and y
      // were perfectly correlated and every bubble sat on one diagonal
      // band through the middle. A scatter that is a line is a lattice
      // wearing a different hat, which is what it replaced.
      // The head's own cells, NOT the crown: the crown sits in a row of
      // its own along the top, and including it fills buckets the head
      // did not — which is how a first draft of this assertion passed
      // against the very scatter it was written to reject.
      const cells = [...withFoam(0.6).matchAll(
        /class="foam-cell svelte[^"]*"[^>]*?cx="([\d.]+)"[^>]*?cy="([\d.]+)"/g,
      )].map((m) => [Number(m[1]), Number(m[2])] as const);
      expect(cells.length).toBeGreaterThan(20);
      const span = (at: 0 | 1) => {
        const values = cells.map((c) => c[at]);
        return [Math.min(...values), Math.max(...values)] as const;
      };
      const [x0, x1] = span(0);
      const [y0, y1] = span(1);
      const bucket = new Set(cells.map(([x, y]) =>
        `${Math.min(2, Math.floor(((x - x0) / (x1 - x0 || 1)) * 3))},`
        + `${Math.min(2, Math.floor(((y - y0) / (y1 - y0 || 1)) * 3))}`));
      // Measured both ways: the correlated pair reaches 6 of the 9 cells
      // of a 3x3 grid (two diagonal bands), and the R2 pair reaches all
      // 9. The bound is 8, which separates them with a cell to spare.
      expect(bucket.size).toBeGreaterThanOrEqual(8);
    });

    it("draws the same picture twice — the scatter is the index, not a die", () => {
      // Not decoration: a `Math.random()` scatter re-rolls on every
      // reactive redraw and the foam twitches, and no server-rendered
      // test could assert anything about it.
      expect(withFoam(0.3)).toBe(withFoam(0.3));
    });

    it("starts modeled flask overflow at the mouth and keeps sealed foam inside", () => {
      const overflow = (boundary: string) => render(Vessel, { props: {
        vessel: { ...vessel, label: "flask", boundary, foam: { ...vessel.foam!, overflow_liters: 0.2 } },
        register: "lv2", effects: [],
      } }).body;
      expect(overflow("open")).toMatch(/class="foam-overflow[^]*?cx="50" cy="7.5"/);
      expect(overflow("sealed")).not.toContain('class="foam-overflow');
    });

    it("draws a longer animated cascade for a larger modelled overflow", () => {
      const spill = (overflowLiters: number) => render(Vessel, { props: {
        vessel: { ...vessel, foam: { ...vessel.foam!, overflow_liters: overflowLiters } },
        register: "lv1",
        effects: [{ kind: "foam", at: Date.now(), magnitude: 1 }],
      } }).body;
      const endY = (html: string) => {
        const path = html.match(/class="foam-spill-flow[^"]*" d="([^"]+)" pathLength="1"/)?.[1];
        if (!path) throw new Error("Missing foam spill path");
        return Number(path.trim().split(/\s+/).at(-1));
      };
      const large = spill(1.015);
      expect(large).toContain('data-foam-overflow-l="1.015"');
      expect(large).toMatch(/class="foam-overflow[^"]*flowing/);
      const small = spill(0.02);
      expect(endY(large)).toBeGreaterThan(endY(small));
      expect(large).toContain('data-foam-spill-reaches-bench="true"');
      expect(large).toContain('class="foam-pool');
      expect(large).toContain('<animateMotion');
      expect(small).not.toContain('class="foam-pool');
    });
  });

  it("draws dissolving grains at different depths and lets every grain finish", () => {
    const dissolving = draw([{
      kind: "dissolve", at: Date.now(), magnitude: 1, reading: 0.01,
    }]);
    expect(dissolving).toContain('class="dissolving-grains');
    expect(dissolving).toContain('data-dissolve-moles="1.000e-2"');
    const depths = [...dissolving.matchAll(/class="dissolving[^"]*" cx="[^"]+" cy="([^"]+)"/g)];
    expect(new Set(depths.map((depth) => depth[1])).size).toBeGreaterThan(3);
    const timings = [...dissolving.matchAll(/--dissolve-time:([\d.]+)s;--dissolve-delay:([\d.]+)s/g)];
    expect(timings).toHaveLength(depths.length);
    for (const [, duration, delay] of timings) {
      expect((Number(duration) + Number(delay)) * 1000).toBeLessThan(effectWindowMs("dissolve"));
    }
  });

  it("draws two settling lots of the same solid and finishes their motion inside the playback window", () => {
    const html = draw([effectFromEvent({
      event: "gravity_settled", seconds: 1,
      separations: [
        { species: "CuO", distance_m: .01, separated_fraction: .25, particle_diameter_um: 40 },
        { species: "CuO", distance_m: .032, separated_fraction: .8, particle_diameter_um: 90 },
      ],
    })!]);
    expect(html).toContain('data-settling-seconds="1"');
    const depths = [...html.matchAll(/class="settling-grain[^"]*" cx="[^"]+" cy="([^"]+)"/g)];
    expect(depths).toHaveLength(13);
    expect(new Set(depths.map((depth) => depth[1])).size).toBeGreaterThan(8);
    const timings = [...html.matchAll(/--settle-duration:([\d.]+)s;--settle-delay:([\d.]+)s/g)];
    expect(timings).toHaveLength(depths.length);
    for (const [, duration, delay] of timings) {
      expect(Number(duration) + Number(delay)).toBeLessThan(1.2);
    }
  });

  /**
   * GUI-128. The seal failing drew eight identical shards at eight fixed
   * angles however hard it failed; only the distance and the ring radius
   * moved with the magnitude.
   */
  describe("a burst is as big as the burst", () => {
    const burst = (magnitude: number): string =>
      render(Vessel, {
        props: { vessel, register: "lv2", effects: [{ kind: "burst", at: Date.now(), magnitude }] },
      }).body;
    const shards = (html: string): number =>
      (html.match(/<path[^>]*--angle:/g) ?? []).length;

    it("throws more shards for a bigger failure", () => {
      expect(shards(burst(0.1))).toBeGreaterThan(0);
      expect(shards(burst(1))).toBeGreaterThan(shards(burst(0.1)));
    });

    it("gives every shard its own reach and spin", () => {
      const html = burst(1);
      expect(new Set([...html.matchAll(/--reach:([\d.]+)/g)].map((m) => m[1])).size)
        .toBeGreaterThan(3);
      expect(new Set([...html.matchAll(/--spin:(\d+)deg/g)].map((m) => m[1])).size)
        .toBeGreaterThan(3);
    });

    it("draws a front with depth and a flash, not one ruled circle", () => {
      const html = burst(0.8);
      expect(html).toContain('class="flash');
      expect(html).toContain('class="second');
    });
  });

  /**
   * GUI-131. `chains-slide-networks-do-not` is ABOUT the difference
   * between two materials at one temperature, and the bench drew the same
   * heated block for both. So what is asserted is the DIFFERENCE, not the
   * presence of a drawing.
   */
  describe("chains slide and networks do not", () => {
    const block = (material: string, over: number, crossLinked: boolean): string =>
      render(Vessel, {
        props: {
          vessel: {
            ...vessel,
            bulk_objects: [{
              material, recipe_id: material.replace(/\s+/g, "-"), amount_g: 20,
              bulk_density_g_per_ml: 0.95, position: "sunk" as const,
              srgb: [200, 190, 175] as [number, number, number],
            }],
          },
          register: "lv2",
          effects: [{
            kind: "polymer", at: Date.now(), durationMs: 4200, magnitude: 0.6,
            polymer: {
              state: crossLinked ? "rigid" as const : (over > 0 ? "softened" as const : "rigid" as const),
              material, crossLinked, reversible: !crossLinked && over > 0,
              temperatureK: 420 + over, thresholdK: 420, overK: over,
            },
          }],
        },
      }).body;

    it("draws the structure, because the structure is the reason", () => {
      expect(block("thermoplastic sheet", 60, false)).toContain("polymer-strand");
    });

    it("a network gets its cross-links; loose chains do not", () => {
      // The cross-links ARE the explanation: a thing tied to itself has
      // nothing to slide.
      expect(block("cured thermoset resin", 60, true)).toContain("polymer-link");
      expect(block("thermoplastic sheet", 60, false)).not.toContain("polymer-link");
    });

    it("the same heat draws two different pictures", () => {
      // The one assertion this whole item exists for.
      expect(block("cured thermoset resin", 60, true))
        .not.toBe(block("thermoplastic sheet", 60, false));
    });

    it("only the chains get the sliding class", () => {
      expect(block("thermoplastic sheet", 60, false)).toContain("softened");
      expect(block("cured thermoset resin", 60, true)).not.toContain("softened");
    });

    it("says what happened in words as well as in line work", () => {
      // The drawing is not the only reader of this bench.
      expect(block("thermoplastic sheet", 60, false)).toMatch(/aria-label="[^"]*480/);
    });

    it("draws for a vessel whose polymer is a SOLID, not a bulk object", () => {
      // The first draft anchored this to `bulk_objects` and covered
      // exactly one of the two materials: the engine files the thermoset
      // as a bulk object and the thermoplastic as a solid, so the one
      // that actually softens drew nothing. Caught in a browser — the
      // scene reported `scene-solid: 1, bulk-object: 0` — and not by any
      // test, which is why this one exists.
      const html = render(Vessel, {
        props: {
          vessel: { ...vessel, bulk_objects: [] },
          register: "lv2",
          effects: [{
            kind: "polymer", at: Date.now(), magnitude: 0.6,
            polymer: {
              state: "softened" as const, material: "thermoplastic sheet",
              crossLinked: false, reversible: true,
              temperatureK: 480, thresholdK: 420, overK: 60,
            },
          }],
        },
      }).body;
      expect(html).toContain("polymer-strand");
      expect(html).toContain("softened");
    });

    it("draws nothing when no polymer was heated", () => {
      expect(render(Vessel, { props: { vessel, register: "lv2", effects: [] } }).body)
        .not.toContain("polymer-strand");
    });
  });

  it("stops both computed motions when reduced motion is requested", () => {
    const source = readFileSync(new URL("./Vessel.svelte", import.meta.url), "utf8");
    const reduced = source.slice(source.indexOf("@media (prefers-reduced-motion: reduce)"));
    expect(reduced).toMatch(/\.foam-state\.changing,[\s\S]*animation: none/);
    const effervescence = readFileSync(new URL("./Effervescence.svelte", import.meta.url), "utf8");
    expect(effervescence).toMatch(/@media \(prefers-reduced-motion: reduce\)[\s\S]*\.running \.bubble,[\s\S]*animation: none/);
  });
});
