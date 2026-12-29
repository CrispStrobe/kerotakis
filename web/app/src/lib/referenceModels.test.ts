import { describe, expect, it } from "vitest";
import { calibrate, fitRate, foamModel, foams, studies } from "./referenceModels";

describe("published metal controls", () => {
  it("recovers independent tabulated Arrhenius slopes within rounding and experimental scatter", () => {
    expect(calibrate(studies.zinc).slope / 1000).toBeCloseTo(30.85, 1);
    expect(Math.abs(calibrate(studies.aluminium).slope / 33510 - 1)).toBeLessThan(.02);
    expect(calibrate(studies.acid).slope).toBeCloseTo(1.81795, 4);
  });

  it("keeps the withheld measurement out of its own prediction", () => {
    const fit = calibrate(studies.zinc);
    const changed = calibrate({ ...studies.zinc, points: [[318,15.56],[328,99],[338,31.11]] });
    expect(changed.checks[0]!.predicted).toEqual(fit.checks[0]!.predicted);
    expect(changed.predict(328)).not.toEqual(fit.predict(328));
    expect(fit.checks[0]!.errorPct).toBeCloseTo(14.379, 3);
    expect(calibrate(studies.aluminium).checks[0]!.errorPct).toBeCloseTo(-3.129, 3);
    expect(calibrate(studies.acid).checks.map(x => x.x)).toEqual([3,4]);
  });

  it("refuses invalid observations and extrapolation", () => {
    for (const study of Object.values(studies)) {
      const fit = calibrate(study);
      for (const x of [NaN, Infinity, fit.min - .01, fit.max + .01]) expect(fit.predict(x)).toBeNull();
      for (const [x] of study.points) expect(fit.predict(x)).toBeGreaterThan(0);
    }
    for (const row of [[1,1],[2,0],[NaN,1],[2,Infinity]] as const) {
      expect(() => fitRate("power", [[1,1],row])).toThrow();
    }
  });
});

describe("air foam column controls", () => {
  it("uses every measured half-time, with no extrapolation beyond it", () => {
    expect(foams).toHaveLength(9);
    foams.forEach(([, , , , height, half], i) => {
      const model = foamModel(i);
      expect(model.predict(0)).toEqual(height);
      expect(model.predict(half)).toBeCloseTo(height / 2, 10);
      expect(model.predict(half / 2)).toBeCloseTo(height / Math.SQRT2, 10);
      for (const x of [-1, half + 1, NaN]) expect(model.predict(x)).toBeNull();
    });
    expect(() => foamModel(-1)).toThrow();
  });
  it("shows both reported half-times at identical listed conditions", () => {
    expect(foamModel(0).halfTimes).toEqual([375]);
    for (const id of [7, 8]) expect(foamModel(id).halfTimes).toEqual([20,25]);
  });
});
