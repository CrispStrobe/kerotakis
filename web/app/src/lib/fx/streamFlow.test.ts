import { describe, expect, it } from "vitest";
import { fillHeight, KINDS } from "../glassware";
import { LiquidMotion, type PourRun } from "./liquidMotion";
import type { LiquidState, Srgb } from "./liquidState";
import { CARRY_MS, fallMs, landed, pourPlan, poured, stream } from "./pourMotion";
import { arrivalShare, flight, flux, impact, jetPath, released, streamWidth } from "./streamFlow";
import { shownHeight } from "./liquidShape";

const colour: Srgb = [66, 122, 184];
const liquid = (volumeL: number): LiquidState => ({
  volumeL, cloudiness: 0, cloud: colour, layers: [{ species: "water", volumeL, srgb: colour }],
});

describe("one flow from the source through the falling column into the receiver", () => {
  it("uses the source bore to time equal transfers and preserves the dose", () => {
    const narrow = pourPlan(KINDS.flask!, .2, .5, 1);
    const wide = pourPlan(KINDS.wide_flask!, .2, .5, 1);
    expect(narrow.runMs).toBeGreaterThan(wide.runMs);
    expect(narrow.width).toBeLessThan(wide.width);
    expect(narrow.movedL).toBe(wide.movedL);
    expect(narrow.width ** 2 * narrow.runMs).toBeCloseTo(wide.width ** 2 * wide.runMs, 8);
    expect(poured(narrow, CARRY_MS + wide.runMs)).toBeLessThan(1);
    expect(landed(narrow, narrow.totalMs + 500, 140)).toBe(1);
  });

  it("matches the derivative of the volume leaving the lip at every height", () => {
    const p = pourPlan(KINDS.flask!, .21, .5, 1);
    const elapsed = .54 * p.runMs;
    for (const point of stream(p, CARRY_MS + elapsed, 120)) {
      const ms = fallMs(point.y);
      const t = elapsed - ms;
      const derivative = (released(p, t + .001) - released(p, t - .001)) * p.runMs / .002;
      expect(flux(p, t) * 1.3).toBeCloseTo(derivative, 7);
      const flow = (point.half * 2 / p.width) ** 2 * flight(ms / 1000).speed / flight(0).speed;
      expect(flow * 1.3).toBeCloseTo(derivative, 7);
    }
  });

  it("keeps the tail falling under gravity, with momentum only on impact", () => {
    const p = { runMs: 880, width: streamWidth(.08, 880) };
    const delay = fallMs(120);
    expect(impact(p, delay - 1, 120)).toBeNull();
    expect(impact(p, delay + p.runMs + 1, 120)).toBeNull();
    const half = p.runMs / 2;
    const fast = impact(p, delay + half, 120)!;
    const slow = impact(p, fallMs(10) + half, 10)!;
    expect(fast.diameter).toBeLessThan(slow.diameter);
    expect(fast.strength).toBeGreaterThan(slow.strength);
    expect(fast.strength).toBeGreaterThan(impact(p, delay + 1, 120)!.strength);
    const tail = jetPath(p, p.runMs + delay / 2, 120, 0);
    expect(tail[0]!.y).toBeCloseTo(flight(delay / 2000).y, 7);
    expect(tail.at(-1)!.y).toBeCloseTo(120, 7);
    expect(tail.at(-1)!.half * 2).toBeCloseTo(impact(p, p.runMs + delay / 2, 120)!.diameter, 8);
  });

  for (const [label, g] of Object.entries(KINDS)) {
    it(label + " credits exactly the liquid reaching the moving surface, even after skipped frames", () => {
      const before = g.fullAtL * .17;
      const amount = g.fullAtL * .75;
      const plan = pourPlan(KINDS.beaker!, amount, 1, 1);
      const setup = () => {
        const run: PourRun = { id: "p", at: 0, start: 0, source: 0, target: 1, plan, colour,
          before: { source: liquid(amount), target: liquid(before) }, travel: 0, lipAt: { x: 48, y: -7 }, surfaceY: g.by };
        const motion = new LiquidMotion(g, 9, liquid(before));
        motion.pourIn([run]);
        motion.setState(liquid(before + amount), 0, [], false);
        return { run, motion };
      };
      const regular = setup(), skipped = setup();
      let previous = 0;
      for (let ms = 0; ms < CARRY_MS + plan.runMs + 520; ms += 5) {
        const h = regular.run.surfaceAt!(ms);
        const arrived = landed(plan, ms, h - regular.run.lipAt.y);
        expect(arrived).toBeGreaterThanOrEqual(previous - 1e-8);
        expect(h).toBeCloseTo(g.by - shownHeight(g, before, before + amount, arrived), 5);
        previous = arrived;
        if (ms % 65 === 0) regular.motion.frame(ms);
        if (ms === 1390) {
          expect(skipped.motion.frame(ms)!.surfaceY).toBeCloseTo(h, 6);
          expect(regular.motion.frame(ms)!.surfaceY).toBeCloseTo(h, 6);
        }
      }
      expect(previous).toBe(1);
    });
  }

  it("allows a falling, as well as a rising, receiver surface", () => {
    expect(arrivalShare(q => 40 + 80 * q, y => 1 - (y - 40) / 80)).toBeCloseTo(.5, 7);
  });

  it("meets the local wave hollow only after impact without delaying the last parcel", () => {
    const plan = pourPlan(KINDS.flask!, .2, .5, -1);
    const contact = CARRY_MS + fallMs(85);
    expect(stream(plan, contact - 2, 85, 3)).toEqual(stream(plan, contact - 2, 85));
    expect(stream(plan, contact + 2, 85, 3).at(-1)!.y).toBeCloseTo(88, 8);
    expect(stream(plan, contact + plan.runMs + 1, 85, 3)).toEqual([]);
  });

  it("dispensed drops arrive once, even on a frame after a long pause", () => {
    const g = KINDS.tube!;
    const motion = new LiquidMotion(g, 3, liquid(.004));
    motion.setState(liquid(.006), 0, [{ at: 1, phase: "liquid", colour, magnitude: 1 }], false);
    const arrival = fallMs(g.by - fillHeight(g, .004) + 30);
    const air = motion.frame(arrival - 1)!;
    expect(air.height).toBeCloseTo(fillHeight(g, .004), 7);
    const after = motion.frame(arrival + 1)!;
    expect(after.height).toBeCloseTo(fillHeight(g, .0044), 7);
    const last = motion.frame(1650);
    if (last) {
      expect(last.drops.filter(d => d.r > 1.5)).toHaveLength(0);
      expect(last.height).toBeCloseTo(fillHeight(g, .006), 7);
    }
  });
});
