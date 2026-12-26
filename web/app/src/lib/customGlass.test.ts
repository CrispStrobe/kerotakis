import { describe, expect, it } from "vitest";
import { customFlaskKind, glassFor, knownGlass, vesselName, KINDS } from "./glassware";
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
