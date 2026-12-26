import { describe, expect, it } from "vitest";
import { KINDS, fillHeight, type Glassware } from "../glassware";
import { foamSpillScale } from "../magnitudes";
import { profileFor } from "./glassProfile";
import { foamTarget } from "./fxPlan";
import { advanceFront, frontShare, frontTiming } from "./foamFront";
import { foamCascade } from "./foamCascade";

function head(g: Glassware, excess: number, share = .42) {
  const liquidLiters = g.fullAtL * share;
  return foamTarget({ volumeLiters: g.fullAtL - liquidLiters + excess, overflowLiters: excess,
    liquidLiters, ageSeconds: 0, srgb: [255, 255, 255] }, g, profileFor(g), g.by - fillHeight(g, liquidLiters, 0))!;
}

describe("the same rising front seen in volume, projected area and height", () => {
  for (const [kind, g] of Object.entries(KINDS)) {
    it(`${kind} follows the frustum volume through the full head`, () => {
      for (const level of [.04, .42, .84]) {
        const { fill, surfaceY } = head(g, .2, level);
        expect(fill).toBeDefined();
        for (let i = 0; i <= 40; ++i) {
          const fraction = i / 40;
          const h = frontShare(fraction, fill!.volume);
          const y = surfaceY - (surfaceY - g.rimY) * h;
          expect(Math.abs(y - (g.by - g.fh * g.volumeToHeight(level + (1 - level) * fraction)))).toBeLessThan(.18);
          const projected = frontShare(fraction, fill!.volume, fill!.area);
          expect(frontShare(projected, fill!.area, fill!.volume)).toBeCloseTo(fraction, 9);
        }
      }
    });

    it(`${kind} reaches the rim in the SVG time and then feeds the spill`, () => {
      const plan = head(g, g.fullAtL * 3);
      const { seconds, easing } = frontTiming(plan, 0);
      const stops = easing.slice(7, -1).split(",").map(Number);
      let area = 0;
      const follow = -Math.expm1(-seconds / (stops.length - 1) / plan.riseSeconds);
      for (const stop of stops) {
        expect(frontShare(area / plan.insideArea, plan.fill!.area)).toBeCloseTo(stop, 3);
        area = advanceFront(area, plan, follow);
      }
      expect(area).toBeGreaterThan(plan.insideArea);
      expect(frontTiming(plan, .7).seconds).toBeLessThan(seconds);
      expect(frontTiming(plan, 1).seconds).toBe(0);
    });
  }

  it("a narrowing neck raises the final portion farther than the same volume in a wide neck", () => {
    const last = (g: Glassware) => {
      const h = head(g, .2);
      return (h.surfaceY - g.rimY) * (1 - frontShare(.95, h.fill!.volume));
    };
    expect(last(KINDS.flask!)).toBeGreaterThan(2 * last(KINDS.wide_flask!));
  });
});

describe("a limited amount of runoff", () => {
  it("resolves the first trickle instead of discarding it below one fiftieth of capacity", () => {
    expect(foamSpillScale(.0001, .25)).toBeGreaterThan(0);
    expect(foamSpillScale(.0001, .25)).toBeLessThan(foamSpillScale(.002, .25));
    const g = KINDS.flask!;
    const tiny = head(g, .0001);
    expect(tiny.pulseArea).toBeGreaterThan(0);
    expect(foamCascade(g, tiny, g.by).reachesBench).toBe(false);
  });

  it("follows each wall, spends area along the path and pools only the remainder", () => {
    for (const g of Object.values(KINDS)) {
      const benchY = g.by + 2.5;
      for (const share of [.001, .05, .6, 3.5, 20]) {
        const plan = head(g, g.fullAtL * share);
        const { streams, width } = foamCascade(g, plan, benchY);
        for (const stream of streams) {
          expect(stream.endY).toBeLessThanOrEqual(benchY);
          if (stream.endY !== benchY) expect(stream.poolArea).toBe(0);
          if (share >= 3.5) expect(stream.poolArea).toBeGreaterThan(0);
          if (share > .001) expect(stream.poolArea + width * stream.distance)
            .toBeCloseTo(plan.spillArea * (.5 - stream.side * .04), 6);
        }
      }
    }
  });

  it("a longer route spends more of the same volume before it hits the bench", () => {
    const g = KINDS.flask!, plan = head(g, 1);
    const run = (y: number) => foamCascade(g, plan, y).streams[0]!;
    expect(run(136).poolWidth).toBeLessThan(run(128).poolWidth);
    expect(run(136).travelSeconds).toBeGreaterThan(run(128).travelSeconds);
  });
});
