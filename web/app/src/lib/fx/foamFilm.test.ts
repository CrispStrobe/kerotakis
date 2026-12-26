import { describe, expect, it } from "vitest";
import { foamFilmPhase } from "./fxRenderer";
import { FILM_INDEX } from "./glassLight";

describe("foam film optics", () => {
  it("uses the same optical path at all three wavelengths as the film drains", () => {
    let previous = Infinity;
    for (let i = 0; i <= 20; i++) {
      const [red, green, blue] = foamFilmPhase(i / 20);
      const opticalNm = red * 650 / (2 * Math.PI);
      expect(opticalNm).toBeLessThan(previous);
      expect(green * 530 / (2 * Math.PI)).toBeCloseTo(opticalNm, 9);
      expect(blue * 460 / (2 * Math.PI)).toBeCloseTo(opticalNm, 9);
      expect(opticalNm / (2 * FILM_INDEX)).toBeCloseTo(480 / (1 + 3 * i / 20), 8);
      previous = opticalNm;
    }
  });

  it("has a bright quarter-wave and a dark half-wave reflection in red", () => {
    const red = (thicknessNm: number) => {
      const age = (480 / thicknessNm - 1) / 3;
      return .5 - .5 * Math.cos(foamFilmPhase(age)[0]);
    };
    expect(red(650 / (4 * FILM_INDEX))).toBeCloseTo(1, 8);
    expect(red(650 / (2 * FILM_INDEX))).toBeCloseTo(0, 8);
  });

  it("remains bounded when a replay restarts or ends", () => {
    expect(foamFilmPhase(-.1)).toEqual(foamFilmPhase(0));
    expect(foamFilmPhase(1.1)).toEqual(foamFilmPhase(1));
    expect(foamFilmPhase(NaN)).toEqual(foamFilmPhase(0));
  });
});
