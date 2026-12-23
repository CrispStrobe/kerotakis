import { describe, expect, it } from "vitest";
import { KINDS } from "../glassware";
import { FOAM_STEP_S, FoamSim, MAX_FOAM_BUBBLES, type FoamTarget } from "./foamSim";
import { glassProfile, profileFor } from "./glassProfile";

const SURFACE = 100;
const target = (insideArea: number, spillArea = 0, age = 0): FoamTarget =>
  ({ surfaceY: SURFACE, insideArea, spillArea, riseSeconds: 0.6, age });

function run(sim: FoamSim, seconds: number): void {
  for (let i = 0; i < Math.round(seconds / FOAM_STEP_S); i += 1) sim.step();
}

describe("the glass the foam stands in", () => {
  it("reads the drawn outline: a flask narrows to its mouth and a beaker does not", () => {
    const beaker = profileFor(KINDS.beaker!);
    const flask = profileFor(KINDS.flask!);
    const width = (g: typeof beaker, y: number) => g.right(y) - g.left(y);
    expect(width(beaker, beaker.rimY + 2)).toBeCloseTo(width(beaker, 90), 0);
    expect(width(flask, flask.rimY + 2)).toBeLessThan(width(flask, 110) * 0.7);
  });

  it("measures the area between two heights", () => {
    const g = glassProfile({ inner: "M 20 10 L 20 110 L 80 110 L 80 10 Z" } as Parameters<typeof glassProfile>[0]);
    expect(g.areaBetween(60, 110)).toBeGreaterThan(2850);
    expect(g.areaBetween(60, 110)).toBeLessThan(3150);
    expect(g.areaBetween(60, 60)).toBeCloseTo(0, 5);
  });
});

describe("foam reaches the height the engine asked for", () => {
  for (const kind of ["beaker", "flask"] as const) {
    it(`${kind}: the head's top lands on the requested line and nothing spills`, () => {
      const glass = profileFor(KINDS[kind]!);
      const wantedTop = glass.rimY + 25;
      const sim = new FoamSim(glass, 134, 3);
      sim.setTarget(target(glass.areaBetween(wantedTop, SURFACE)));
      run(sim, 9);
      expect(Math.abs(sim.headTop() - wantedTop)).toBeLessThan(6);
      expect(sim.spilledArea()).toBe(0);
      for (let i = 0; i < sim.count; i += 1) {
        expect(sim.x[i]! - sim.r[i]!).toBeGreaterThan(glass.left(sim.y[i]!) - 0.6);
        expect(sim.x[i]! + sim.r[i]!).toBeLessThan(glass.right(sim.y[i]!) + 0.6);
        expect(sim.y[i]!).toBeLessThanOrEqual(SURFACE);
      }
    }, 30_000);
  }

  it("more engine overflow puts more foam over the rim, and none puts none", () => {
    const glass = profileFor(KINDS.flask!);
    const full = glass.areaBetween(glass.rimY, SURFACE);
    const spilled = [0, 700, 2200].map((spill) => {
      const sim = new FoamSim(glass, 134, 3);
      sim.setTarget(target(full, spill));
      run(sim, 7);
      return sim.spilledArea();
    });
    expect(spilled[0]!).toBeLessThan(60);
    expect(spilled[1]!).toBeGreaterThan(300);
    expect(spilled[2]!).toBeGreaterThan(spilled[1]! * 1.8);
  }, 30_000);

  it("a wide mouth cannot carry a column: the excess goes over the side", () => {
    const glass = profileFor(KINDS.beaker!);
    const sim = new FoamSim(glass, 134, 3);
    sim.setTarget(target(glass.areaBetween(glass.rimY, SURFACE), 2300));
    run(sim, 10);
    expect(sim.spilledArea()).toBeGreaterThan(1000);
    // Spilled foam rests on the bench, not through it.
    for (let i = 0; i < sim.count; i += 1) expect(sim.y[i]!).toBeLessThanOrEqual(134);
  }, 30_000);
});

describe("foam over time", () => {
  const glass = profileFor(KINDS.beaker!);

  it("collapses when the engine reports less of it, and to nothing at zero", () => {
    const sim = new FoamSim(glass, 134, 5);
    sim.setTarget(target(2500));
    run(sim, 5);
    const high = sim.area();
    sim.setTarget(target(1000, 0, 0.8));
    run(sim, 5);
    expect(high).toBeGreaterThan(2200);
    expect(sim.area()).toBeLessThan(1250);
    sim.setTarget(target(0, 0, 1));
    run(sim, 8);
    expect(sim.count).toBe(0);
  }, 30_000);

  it("is the same foam on a replay and a different one in another vessel", () => {
    const make = (seed: number) => {
      const sim = new FoamSim(glass, 134, seed);
      sim.setTarget(target(1500, 0, 0.3));
      run(sim, 2);
      return Array.from(sim.x.slice(0, sim.count));
    };
    expect(make(7)).toEqual(make(7));
    expect(make(7)).not.toEqual(make(8));
  }, 30_000);

  it("comes to rest so the clock can stop, inside its bubble budget", () => {
    const sim = new FoamSim(glass, 134, 5);
    sim.setTarget(target(glass.areaBetween(glass.rimY, SURFACE), 3400));
    run(sim, 17);
    expect(sim.settled).toBe(true);
    expect(sim.count).toBeLessThanOrEqual(MAX_FOAM_BUBBLES);
    expect(Array.from(sim.y.slice(0, sim.count)).every(Number.isFinite)).toBe(true);
  }, 30_000);

  it("draws no foam that nothing asked for", () => {
    const sim = new FoamSim(glass, 134, 5);
    run(sim, 2);
    expect(sim.count).toBe(0);
    expect(sim.settled).toBe(true);
  });
});
