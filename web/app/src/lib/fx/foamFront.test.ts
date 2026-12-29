import { describe, expect, it } from "vitest";
import { glassFor, KINDS, fillHeight, type Glassware } from "../glassware";
import { foamSpillScale } from "../magnitudes";
import { profileFor } from "./glassProfile";
import { foamTarget } from "./fxPlan";
import { advanceFront, frontShare, frontTiming } from "./foamFront";
import { foamCascade } from "./foamCascade";
import { runoffWalls } from "./foamRunoff";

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

  it("uses the same volume clock for different profiles at equal headroom and flow", () => {
    for (const share of [.04, .44, .84, .96]) {
      for (const excess of [.0001, .05, .89]) {
        const narrow = head(KINDS.flask!, excess, share);
        const wide = head(KINDS.wide_flask!, excess, share);
        const { seconds } = frontTiming(narrow, 0);
        expect(seconds).toBeCloseTo(frontTiming(wide, 0).seconds, 10);
        // Between the playback limits the first-order arrival is set by
        // the actual litres left to fill, independent of the drawn spill.
        if (excess === .05) {
          expect(seconds).toBeCloseTo(narrow.riseSeconds * Math.log1p(.25 * (1 - share) / excess), 10);
        }
        const halfway = [narrow, wide].map(plan => {
          const area = advanceFront(0, plan, -Math.expm1(-.5 * seconds / plan.riseSeconds));
          return frontShare(area / plan.insideArea, plan.fill!.area);
        });
        if (share === .44) expect(Math.abs(halfway[0]! - halfway[1]!)).toBeGreaterThan(.05);
      }
    }
  });

  it("carries a partial tick over the rim even if the spill drawing is rescaled", () => {
    const plan = head(KINDS.flask!, .05);
    for (const factor of [.1, 1, 3]) {
      const target = { ...plan, spillArea: plan.spillArea * factor };
      const start = .46;
      const initialArea = frontShare(start, undefined, plan.fill!.area) * plan.insideArea;
      const time = frontTiming(plan, start).seconds;
      expect(frontTiming(target, start).seconds).toBe(time);
      const step = (duration: number) => -Math.expm1(-duration / plan.riseSeconds);
      expect(advanceFront(initialArea, target, step(time))).toBeCloseTo(plan.insideArea, 7);
      const expected = plan.insideArea + target.spillArea * step(.1);
      for (const ticks of [1, 3, 60]) {
        let area = initialArea;
        const follow = step((time + .1) / ticks);
        for (let i = 0; i < ticks; i++) area = advanceFront(area, target, follow);
        expect(area).toBeCloseTo(expected, 7);
      }
    }
  });

  it("keeps a flood legible while the strength of the jet still depends on flow", () => {
    const g = KINDS.wide_flask!;
    const strong = head(g, .89), weaker = head(g, .2);
    expect(frontTiming(strong, 0).seconds).toBeCloseTo(frontTiming(weaker, 0).seconds, 10);
    expect(frontTiming(strong, 0).seconds).toBeGreaterThan(.5);
    expect(strong.exitSpeed).toBeGreaterThan(weaker.exitSpeed!);
    expect(strong.spillArea).toBeGreaterThan(weaker.spillArea);
  });

  it("uses the visible head when the reported excess leaves no internal volume", () => {
    const g = KINDS.flask!;
    const plan = foamTarget({ volumeLiters: .1, overflowLiters: .1, liquidLiters: .11,
      ageSeconds: 0, srgb: [255, 255, 255] }, g, profileFor(g), g.by - fillHeight(g, .11, 0))!;
    expect(advanceFront(0, plan, 1)).toBeCloseTo(plan.insideArea + plan.spillArea, 8);
    expect(frontTiming(plan, 0).seconds).toBeGreaterThan(0);
    expect(frontTiming(plan, 0).easing).not.toContain("NaN");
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

  it("retains each earlier trickle and waits for more foam before growing its own pool", () => {
    for (const [kind, g] of Object.entries(KINDS)) {
      const bench = g.by + 2.5;
      const next = head(g, 4 * g.fullAtL);
      for (const priorShare of [.0001, .05, .25, .6, 1, 2, 3]) {
        const before = head(g, priorShare * g.fullAtL);
        const old = foamCascade(g, { ...before, pulseArea: 0, exitSpeed: 0 }, bench);
        const incoming = foamCascade(g, { ...next, pulseArea: next.spillArea - before.spillArea }, bench);
        for (const [index, stream] of incoming.streams.entries()) {
          const earlier = old.streams[index]!;
          expect(stream.standing!.endY, kind).toBeCloseTo(earlier.endY);
          expect(stream.previousWidth).toBeCloseTo(old.width);
          expect(stream.initialScale * stream.poolWidth).toBeCloseTo(earlier.poolWidth);
          expect(stream.initialScale).toBeLessThanOrEqual(1);
          if (earlier.endY < bench) expect(stream.initialScale).toBe(0);
          expect(stream.poolX).toBe(earlier.poolX);
        }
      }
      const fresh = foamCascade(g, next, bench);
      const settled = foamCascade(g, { ...next, pulseArea: 0, exitSpeed: 0 }, bench);
      for (const [index, stream] of fresh.streams.entries()) {
        expect(stream.standing).toBeNull();
        expect(stream.initialScale).toBe(0);
        // Ending a crest must not reroute the film or enlarge the puddle.
        expect(stream.curve).toEqual(settled.streams[index]!.curve);
        expect(stream.poolPath).toEqual(settled.streams[index]!.poolPath);
      }
    }
  });

  it("anchors the entire expanding footprint outside a rounded foot and inside its bench", () => {
    for (const [kind, g] of Object.entries(KINDS)) {
      const walls = runoffWalls(profileFor(g));
      for (const bench of [g.by + 2.5, 136]) {
        for (const stream of foamCascade(g, head(g, 20 * g.fullAtL), bench).streams) {
          const { side, poolX, poolWidth, poolTransform } = stream;
          const wall = side < 0 ? walls.left : walls.right;
          const [, , shear] = poolTransform.slice(7, -1).split(" ").map(Number);
          expect(poolX).toBe(wall(bench));
          for (let i = 0; i <= 40; i++) {
            const h = stream.poolHeight * i / 40;
            const x = poolX - h * shear!;
            expect(side * (x - wall(bench - h)), kind).toBeGreaterThanOrEqual(-1e-6);
            const reach = 2 * poolWidth * Math.sqrt(1 - (i/40) ** 2);
            expect(Math.abs(x - 50) + reach).toBeLessThan(85);
          }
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

it("redistributes aging runoff without losing projected area at the puddle width limit", () => {
  const g = KINDS.flask!, bench = g.by + 2;
  const target = head(g, 20 * g.fullAtL);
  const fresh = foamCascade(g, target, bench);
  const aged = foamCascade(g, { ...target, age: 1 }, bench);
  expect(aged.width).toBeLessThan(fresh.width);
  for (const flow of [fresh, aged]) {
    const total = flow.streams.reduce((sum, s) =>
      sum + s.distance * flow.width + Math.PI * s.poolWidth * s.poolHeight / 2, 0);
    expect(total).toBeCloseTo(target.spillArea, 7);
  }
  expect(aged.streams[0]!.poolArea).toBeGreaterThan(fresh.streams[0]!.poolArea);
});

it("keeps a deep pool clear of the foot and on the bench even at the widest bore", () => {
  for (const base of [97, 99]) {
    const g = glassFor(`flask_p_pet_3_0x${base}_10x99_126x99`);
    const bench = g.by + 2.5;
    const walls = runoffWalls(profileFor(g));
    const { streams } = foamCascade(g, { ...head(g, 20 * g.fullAtL), age: 1 }, bench);
    for (const s of streams) {
      expect(s.bounded).toBe(base === 97);
      if (!s.bounded) {
        expect(Math.abs(s.poolX - 50) + 2 * s.poolWidth).toBeLessThan(85);
        continue;
      }
      const points = s.poolPath.slice(1, -2).split(" L").map(p => p.split(" ").map(Number) as [number, number]);
      let twice = 0;
      for (const [i, [x, y]] of points.entries()) {
        const [u, v] = points[(i+1) % points.length]!;
        twice += x*v - y*u;
        const wall = s.side < 0 ? walls.left : walls.right;
        expect(Math.abs(s.poolX - 50) + x).toBeLessThan(85);
        expect(x + s.side * (s.poolX - wall(bench+y))).toBeGreaterThanOrEqual(-1e-6);
      }
      expect(Math.abs(twice)/2).toBeCloseTo(s.poolArea, 7);
    }
  }
});

it("a longer neck damps the crest without changing the amount spilled", () => {
  const short = glassFor("flask_18_15_45"), long = glassFor("flask_18_45_45");
  const a = head(short,.09), b = head(long,.09);
  expect(short.mouthMm).toBeCloseTo(long.mouthMm,6);
  expect(b.exitSpeed).toBeLessThan(a.exitSpeed!);
  expect(a.spillArea).toEqual(b.spillArea);
});
