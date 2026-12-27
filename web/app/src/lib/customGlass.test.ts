import { describe, expect, it } from "vitest";
import { fillHeight, flaskFrame, flaskScale, customFlaskKind, glassFor, knownGlass, vesselName, KINDS } from "./glassware";
import { starterGlass, starterKinds } from "./starters";
import { profileFor } from "./fx/glassProfile";
import { pourPlan } from "./fx/pourMotion";

describe("250 mL flasks with independently adjustable dimensions", () => {
  it("integrates to the specified physical capacity through the full range", () => {
    for (const mouth of [12, 18, 30, 42]) for (const neck of [10, 30, 45]) for (const shoulder of [10, 45, 60]) {
      const kind = customFlaskKind(mouth, neck, shoulder);
      const g = glassFor(kind);
      expect(knownGlass(kind)).toBe(g);
      expect(g.mouthMm).toBeCloseTo(mouth, 9);
      expect(g.fullAtL).toBe(.25);
      expect(g.heightCm).toBe(12.5);
      const mm = 125 / g.fh;
      const profile = profileFor(g);
      expect((profile.rimRight - profile.rimLeft) * mm).toBeCloseTo(mouth, 4);
      expect(g.sections.at(-1)!.height * mm).toBeCloseTo(neck, 7);
      expect(g.sections.at(-2)!.height * mm).toBeCloseTo(shoulder, 7);
      expect(g.iw).toBeLessThan(96);
      // Independent midpoint quadrature using the piecewise-linear walls.
      let volume = 0;
      for (const segment of g.sections) {
        for (let i = 0; i < 500; i++) {
          const d = segment.a + (segment.b - segment.a) * (i + .5) / 500;
          volume += Math.PI * (d * mm / 2) ** 2 * segment.height * mm / 500;
        }
      }
      expect(volume / 1000).toBeCloseTo(250, 3);
      for (const v of [0, .001, .25, .6, .95, .99999, 1]) {
        expect(g.heightToVolume(g.volumeToHeight(v))).toBeCloseTo(v, 10);
      }
    }
  });

  it("changes the final centimetre and the discharge even with the same neck length", () => {
    const [a, b] = [16, 32].map(d => glassFor(customFlaskKind(d, 30, 45)));
    const last = (d: number) => 1 - glassFor(customFlaskKind(d, 30, 45)).heightToVolume(115 / 125);
    expect(last(32) / last(16)).toBeCloseTo(4, 9);
    expect(pourPlan(a!, .2, .5, 1).runMs).toBeGreaterThan(pourPlan(b!, .2, .5, 1).runMs);
    expect(vesselName("flask_16_30_45")).toBe("flask");
  });

  it("does not mistake arbitrary save labels for dimensions", () => {
    for (const key of ["flask_12_10_61", "flask_11_30_40", "flask_18_46_25", "flask_018_30_45",
      "flask_18_30_45x", "flask_18_30_45\n", "constructor", "__proto__"]) {
      expect(knownGlass(key)).toBeUndefined();
      expect(glassFor(key)).toBe(KINDS.beaker);
    }
    expect(() => customFlaskKind(20.1, 25, 40)).toThrow(RangeError);
  });
});

describe("equal doses in sized glassware", () => {
  it("uses one ruler for the same 125 mL and preserves the original 250 mL spelling", () => {
    const shape = { mouth: 18, neck: 30, shoulder: 45 };
    const pair = starterKinds(starterGlass("custom_pair", shape, { ...shape, capacity: 500 }));
    expect(pair).toEqual(["flask_18_30_45", "flask_18_30_45_500_200"]);
    expect(flaskFrame(pair)).toBe(20);
    const labels = [...pair, customFlaskKind(18, 30, 45, 750)];
    const frame = flaskFrame(labels);
    const levels = [3.6402701646293636, 3.7208304936447183, 3.3190534175666926];
    labels.forEach((label, i) => {
      const g = glassFor(label);
      const scale = flaskScale(label, frame);
      expect(g.fh * scale / g.heightCm).toBeCloseTo(119 / 25, 10);
      expect(fillHeight(g, .125, 0) * scale * frame / 119).toBeCloseTo(levels[i]!, 9);
      expect(g.mouthMm).toBeCloseTo(18, 9);
    });
  });

  it("integrates both larger bottles at every corner of the designer", () => {
    for (const size of [500, 750] as const) for (const d of [12, 42])
      for (const n of [10, 45]) for (const s of [10, 60]) {
        const g = glassFor(customFlaskKind(d, n, s, size));
        const mm = g.heightCm * 10 / g.fh;
        expect(g.iw).toBeLessThan(96);
        expect(g.iw * mm).toBeGreaterThan(d);
        const ml = g.sections.reduce((sum, p) =>
          sum + Math.PI * p.height * (p.a ** 2 + p.a * p.b + p.b ** 2) * mm ** 3 / 12000, 0);
        expect(ml).toBeCloseTo(size, 8);
        expect(g.heightToVolume(g.volumeToHeight(.125 / g.fullAtL))).toBeCloseTo(125 / size, 10);
      }
    for (const suffix of ["_250_125", "_500", "_500_050", "_0500_200", "_500_200_1", "_500_250"]) {
      expect(knownGlass("flask_18_30_45" + suffix)).toBeUndefined();
    }
  });
});
