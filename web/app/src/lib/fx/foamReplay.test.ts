import { describe, expect, it } from "vitest";
import { fillHeight, KINDS } from "../glassware";
import { foamTarget } from "./fxPlan";
import { FoamSim, type FoamTarget } from "./foamSim";
import { profileFor } from "./glassProfile";

for (const name of ["flask", "wide_flask"]) {
  const g = KINDS[name]!;
  const glass = profileFor(g);
  const surface = g.by - fillHeight(g, .11, 0);
  const height = surface - glass.rimY;
  const make = () => new FoamSim(glass, g.by + 2.5, 396);
  function dose(overflow: number, added: number, pulseId: number): FoamTarget {
    return { ...foamTarget({
      liquidLiters: .11, volumeLiters: .14 + overflow, overflowLiters: overflow, addedLiters: added,
      productionSeconds: 1, srgb: [245,245,245], ageSeconds: .3,
    }, g, glass, surface)!, pulseId, startHeight: height };
  }
  function advance(sim: FoamSim, next: FoamTarget, steps: number, replay?: number) {
    for (let i = 0; i < steps; i++) {
      sim = sim.forReplay(replay, next.pulseId);
      sim.setTarget(next);
      sim.step();
    }
    return sim;
  }

  describe(name + " with foam already present", () => {
    it("resumes the precise moving head and spent runoff with each replay", () => {
      const old = dose(.44, 0, 1);
      const sim = advance(make(), old, 15);
      const before = sim.spilledArea();
      expect(before).toBeGreaterThan(old.spillArea * .8);
      const next = dose(.47, .03, 2);
      advance(sim, next, 20);
      const observed = [sim.headTop(), sim.area(), sim.spilledArea(), sim.speed, sim.count, sim.tag[sim.count - 1]];
      // The effect can expire long before a learner asks to watch it.
      advance(sim, { ...next, pulseId: undefined, pulseArea: 0, exitSpeed: 0 }, 4);
      let replay = sim;
      for (const id of [3, 4]) {
        replay = replay.forReplay(id, 2);
        expect(replay.spilledArea()).toBe(before);
        replay = advance(replay, next, 20, id);
        expect([replay.headTop(), replay.area(), replay.spilledArea(), replay.speed,
          replay.count, replay.tag[replay.count - 1]]).toEqual(observed);
      }
      expect(replay.forReplay(5, 99).count).toBe(0);
      expect(replay.forReplay(6, 6).count).toBe(0);
    });

    it("reconstructs the old head on a late mount, including a draining pool", () => {
      for (const added of [.03, 0]) {
        const sim = make().forReplay(23, 20);
        const plan = dose(.47, added, 20);
        sim.setTarget(plan);
        const outside = plan.spillArea - plan.pulseArea!;
        expect(sim.goalArea).toBeCloseTo(plan.insideArea + outside);
        expect(sim.spilledArea()).toBeCloseTo(outside, 2);
        expect(Math.abs(sim.headTop() - glass.rimY)).toBeLessThan(9);
        expect(sim.count).toBeLessThanOrEqual(sim.capacity);
        sim.step();
        expect(sim.spilledArea()).toBeGreaterThan(outside * .9);
      }
    });

    it("retains a partial head but starts an emptied glass from zero", () => {
      const plan = { ...dose(.1, .1, 2), startHeight: .3 * height };
      const replay = make().forReplay(3, 2);
      replay.setTarget(plan);
      expect(replay.spilledArea()).toBe(0);
      expect(replay.area()).toBeCloseTo(glass.areaBetween(surface - .3 * height, surface), 2);
      const fresh = replay.forReplay(4, 4);
      fresh.setTarget({ ...plan, startHeight: 0, pulseId: 4 });
      expect(fresh.count).toBe(0);
    });
  });
}
