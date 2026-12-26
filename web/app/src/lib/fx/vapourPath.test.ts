import { describe, expect, it } from "vitest";
import { KINDS } from "../glassware";
import { profileFor, WALL_THICKNESS } from "./glassProfile";
import { VesselParticles } from "./fxParticles";
import { vapourPlan, type FxPlan } from "./fxPlan";
import { SpriteBatch } from "./spriteBatch";
import { vapourPoint, vapourTrace } from "./vapourPath";

const scene: FxPlan = {
  surfaceY: 94, depositY: 119, floorY: 124, liquidColour: [.9, .9, 1],
  foam: null, gas: [], vapour: vapourPlan(.8, true), grains: [], flame: null, burst: null,
};

describe("vapour through the mouth", () => {
  for (const [label, g] of Object.entries(KINDS)) {
    const glass = profileFor(g);
    const bench = g.by + 2.5;
    it(label + " follows a continuous route up the bore, over the lip and down the exterior", () => {
      const plan = vapourPlan(1, true, g.mouthAreaCm2);
      let clearance = Infinity, leap = 0;
      for (const lane of [-1, -.02, .02, 1]) {
        for (const seed of [0, .45, 1]) {
          let last;
          for (let i = -300; i <= 300; i++) {
            const point = vapourPoint(glass, bench, plan, lane, seed, i / 300, glass.floorY - 5);
            const { x, y } = point;
            if (i <= 0) clearance = Math.min(clearance, x - glass.left(y), glass.right(y) - x);
            else if (y >= glass.rimY) {
              clearance = Math.min(clearance, (lane < 0 ? glass.left(y) - x : x - glass.right(y)) - WALL_THICKNESS);
            }
            if (last) leap = Math.max(leap, Math.hypot(last.x - x, last.y - y));
            last = point;
          }
          expect(last!.y).toBeLessThan(bench);
          expect(last!.y).toBeGreaterThan(glass.rimY);
          const trace = vapourTrace(glass, bench, plan, lane, seed);
          expect(trace).toContain("L" + last!.x.toFixed(2) + " " + last!.y.toFixed(2));
        }
      }
      expect(clearance).toBeGreaterThan(0);
      expect(leap).toBeLessThan(3);
    });

    it(label + " releases warm wisps above the opening", () => {
      const plan = vapourPlan(.8, false, g.mouthAreaCm2);
      const points = [0, .1, .3, .7, 1].map(u => vapourPoint(glass, bench, plan, .7, .31, u));
      expect(points[0]!.y).toBe(glass.rimY);
      for (let i = 1; i < points.length; i++) expect(points[i]!.y).toBeLessThan(points[i - 1]!.y);
    });
  }

  it("concentrates a given release through a smaller bore without adding vapour", () => {
    const [narrow, wide] = ["flask", "wide_flask"].map(kind => vapourPlan(.8, false, KINDS[kind]!.mouthAreaCm2));
    expect(narrow!.reach).toBeGreaterThan(wide!.reach);
    expect(narrow!.perSecond).toBe(wide!.perSecond);
  });

  it("clips rising parcels inside the vessel and never lets them escape a newly fitted lid", () => {
    const p = new VesselParticles(profileFor(KINDS.flask!), 134, 11);
    const inside = new SpriteBatch(), outside = new SpriteBatch();
    for (let i = 0; i < 15; i++) p.step(scene, 1/60);
    p.drawInside(inside, scene);
    p.drawOutside(outside, scene);
    expect(inside.count).toBeGreaterThan(0);
    expect(outside.count).toBe(0);
    const closed = { ...scene, covered: true };
    p.step(closed, 1/60);
    expect(p.idle).toBe(true);
    for (let i = 0; i < 80; i++) p.step(scene, 1/60);
    const escaped = p.puffs.filter(puff => puff.age >= puff.arrival);
    p.step(closed, 1/60);
    inside.clear();
    p.drawInside(inside, closed);
    p.drawOutside(outside, closed);
    expect(inside.count).toBe(0);
    expect(outside.count).toBeGreaterThan(0);
    expect(p.puffs).toEqual(escaped);
    for (let i = 0; i < 240; i++) p.step(closed, 1/60);
    expect(p.idle).toBe(true);
  });
});
