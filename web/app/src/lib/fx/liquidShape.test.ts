import { describe, expect, it } from "vitest";
import { customFlaskKind, fillHeight, glassFor, KINDS } from "../glassware";
import { LiquidMotion, type PourRun } from "./liquidMotion";
import type { LiquidState } from "./liquidState";
import { downIn, emptyAngle, liquidDepth, tiltedShare } from "./liquidShape";
import { CARRY_MS, pourPlan, sourceVolume, tilt } from "./pourMotion";

describe("volume in a tipped vessel", () => {
  it("empties short necks over broad shoulders and keeps even a 1 mL pour attached", () => {
    for (const size of [250, 500, 750] as const) for (const mouth of [12, 42]) for (const neck of [10, 45]) for (const shoulder of [10, 60]) {
      const g = glassFor(customFlaskKind(mouth, neck, shoulder, size));
      for (const side of [-1, 1] as const) {
        const plan = pourPlan(g, .001, 1, side);
        const atLip = (angle: number) => {
          const d = downIn(angle);
          return tiltedShare(g, d, plan.lip[0] * d[0] + plan.lip[1] * d[1]);
        };
        expect(atLip(side * emptyAngle(g))).toBeLessThan(1e-10);
        for (const t of [0, .4, .865, .997, 1]) {
          const ms = CARRY_MS + plan.runMs * t;
          expect(atLip(tilt(plan, ms)) * g.fullAtL).toBeCloseTo(sourceVolume(plan, ms), 6);
        }
      }
    }
  });

  it("integrates the circular wedge cut from a straight-sided beaker", () => {
    const g = KINDS.beaker!;
    // Plane from the rim to the centre of the base. The wedge's height
    // increases linearly across a half-disc whose centroid is 4r/(3π).
    // It holds 2/(3π) of capacity although it covers 1/4 of the drawing.
    const angle = Math.atan(g.fh / (g.iw / 2));
    const down = downIn(angle);
    const depth = 50 * down[0] + g.by * down[1];
    expect(tiltedShare(g, down, depth)).toBeCloseTo(2 / (3 * Math.PI), 5);
    expect(liquidDepth(g, down, 2 / (3 * Math.PI))).toBeCloseTo(depth, 3);
  });

  for (const [kind, g] of Object.entries(KINDS)) {
    it(kind + " recovers upright volumes, mirror symmetry and partial layers", () => {
      for (const share of [.001, .06, .33, .71, .999]) {
        const y = g.by - g.fh * g.volumeToHeight(share);
        expect(tiltedShare(g, downIn(0), y)).toBeCloseTo(share, 9);
        expect(tiltedShare(g, downIn(.00001), y + .0005)).toBeCloseTo(share, 5);
        for (const angle of [.12, .66, 1.4, Math.PI / 2, 1.94]) {
          const down = downIn(angle);
          const cut = liquidDepth(g, down, share);
          expect(tiltedShare(g, down, cut)).toBeCloseTo(share, 5);
          expect(tiltedShare(g, [-down[0], down[1]], cut - 100 * down[0])).toBeCloseTo(share, 5);
          expect(tiltedShare(g, [-down[0], -down[1]], -cut)).toBeCloseTo(1 - share, 5);
        }
      }
    });

    it(kind + " keeps the stream attached throughout a pour, including between sampled angles", () => {
      let worst = 0;
      for (const fill of [.01, .35, .9, 1]) for (const side of [-1, 1] as const) {
        const plan = pourPlan(g, fill * g.fullAtL, 1, side);
        for (let i = 0; i < 53; i++) {
          const ms = CARRY_MS + plan.runMs * (i + .2) / 53;
          const down = downIn(tilt(plan, ms));
          const depth = plan.lip[0] * down[0] + plan.lip[1] * down[1];
          const target = sourceVolume(plan, ms) / g.fullAtL;
          worst = Math.max(worst, Math.abs(tiltedShare(g, down, depth) - target));
        }
      }
      expect(worst).toBeLessThan(.000005);
    });
  }

  it("removes the visibility allowance at the lip and limits slosh even on a long carry", () => {
    const g = KINDS.flask!;
    const colour = [20, 40, 220] as const;
    const wet = (volumeL: number): LiquidState => ({
      volumeL, cloudiness: 0, cloud: colour, layers: [{ species: "water", volumeL, srgb: colour }],
    });
    const source = wet(g.fullAtL * .01);
    const plan = pourPlan(g, source.volumeL, .5, 1);
    const run: PourRun = { id: "pour", source: 0, target: 1, at: 0, start: 0, plan, colour,
      before: { source, target: wet(.1) }, lipAt: { x: 46, y: -3 }, travel: 340, surfaceY: 105 };
    const motion = new LiquidMotion(g, 9, source);
    motion.pourOut([run]);
    motion.setState(wet(source.volumeL / 2), 0, [], false);
    expect(motion.frame(0)!.height).toBe(fillHeight(g, source.volumeL));
    let swing = 0;
    for (let ms = 16; ms < plan.totalMs; ms += 16) {
      const frame = motion.frame(ms)!;
      const down = downIn(frame.tilt + frame.lag);
      const depth = plan.lip[0] * down[0] + plan.lip[1] * down[1];
      const shown = g.heightToVolume(frame.height / g.fh);
      expect(tiltedShare(g, down, depth)).toBeGreaterThanOrEqual(shown - 1e-5);
      if (ms >= CARRY_MS && ms <= CARRY_MS + plan.runMs) {
        expect(frame.lag).toBe(0);
        expect(shown * g.fullAtL).toBeCloseTo(sourceVolume(plan, ms), 9);
      } else swing = Math.max(swing, Math.abs(frame.lag));
    }
    expect(swing).toBeGreaterThan(.01);
    expect(motion.frame(plan.totalMs - .1)!.height).toBeCloseTo(fillHeight(g, source.volumeL / 2), 4);
  });
});
