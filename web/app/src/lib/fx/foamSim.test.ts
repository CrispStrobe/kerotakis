import { describe, expect, it } from "vitest";
import { KINDS } from "../glassware";
import { foamCellScale, FOAM_PACKING, FOAM_STEP_S, FoamSim, MAX_FOAM_BUBBLES, type FoamTarget } from "./foamSim";
import { runoffWalls } from "./foamRunoff";
import { foamTarget } from "./fxPlan";
import { glassProfile, profileFor, WALL_THICKNESS } from "./glassProfile";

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

describe("foam sliding down the outside of the glass", () => {
  it("clears every silhouette around the whole disc, including shoulders and rounded feet", () => {
    for (const [kind, geometry] of Object.entries(KINDS)) {
      const glass = profileFor(geometry);
      const walls = runoffWalls(glass);
      let minimumGap = Infinity;
      for (let y = glass.rimY; y <= glass.floorY; y += .37) {
        for (const radius of [.25, 1.3, 2.1, 3.8, 4.62]) {
          const left = walls.left(y, radius), right = walls.right(y, radius);
          for (let n = -16; n <= 16; n++) {
            const dy = n * radius / 16;
            const dx = Math.sqrt(radius * radius - dy * dy);
            minimumGap = Math.min(minimumGap,
              glass.left(y + dy) - left - dx, right - glass.right(y + dy) - dx);
          }
        }
      }
      // The half-unit tables interpolate across corners.
      expect(minimumGap, kind).toBeGreaterThan(WALL_THICKNESS - .04);
    }
    const tube = profileFor(KINDS.tube!);
    expect(runoffWalls(tube).right(tube.floorY)).toBeGreaterThan(tube.right(tube.floorY) + 8);
  });

  // Isolate contact dynamics from gas production with a single released disc.
  const radius = 1.5;
  function released(kind: string, y: number, gap: number) {
    const glass = profileFor(KINDS[kind]!);
    const sim = new FoamSim(glass, glass.floorY);
    const area = Math.PI * radius ** 2 / FOAM_PACKING;
    sim.setTarget({ ...target(0, area), surfaceY: glass.rimY });
    sim.count = 1;
    sim.goalArea = area;
    sim.rest[0] = sim.r[0] = radius;
    sim.x[0] = runoffWalls(glass).right(y, radius) + gap;
    sim.y[0] = y;
    return sim;
  }

  it("a wet strand follows both inclines while a detached one falls straight", () => {
    for (const [kind, start, direction] of [["flask", 75, 1], ["crucible", 98, -1]] as const) {
      const wet = released(kind, start, 0), free = released(kind, start, 12);
      const wetX = wet.x[0]!, freeX = free.x[0]!;
      run(wet, 1);
      run(free, 1);
      expect((wet.x[0]! - wetX) * direction).toBeGreaterThan(1);
      expect(wet.x[0]).toBeCloseTo(runoffWalls(wet.glass).right(wet.y[0]!, radius), 2);
      expect(free.x[0]).toBe(freeX);
      expect(free.y[0]).toBeGreaterThan(wet.y[0]!);
    }
  });

  it("spreads on impact, stops drifting and resettles if the bench moves", () => {
    const sim = released("beaker", 100, 8);
    const before = sim.x[0]!;
    run(sim, 3);
    const pooled = sim.x[0]!;
    expect(pooled).toBeGreaterThan(before + .2);
    expect(sim.y[0]! + radius).toBeCloseTo(sim.benchY);
    run(sim, 1);
    expect(sim.x[0]).toBeCloseTo(pooled, 3);
    expect(sim.settled).toBe(true);
    sim.benchY = 134;
    expect(sim.settled).toBe(false);
    run(sim, 2);
    expect(sim.y[0]! + radius).toBeCloseTo(134);
    expect(sim.settled).toBe(true);
    sim.benchY = sim.glass.floorY;
    sim.step();
    expect(sim.y[0]! + radius).toBeCloseTo(sim.benchY);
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

  function settle(sim: FoamSim, plan: FoamTarget) {
    sim.setTarget(plan);
    for (let i = 0; i < 960 && !sim.settled; i++) {
      sim.setTarget(plan);
      sim.step();
    }
    expect(sim.settled).toBe(true);
  }

  it("ages a settled head once per bench interval while keeping its area and height", () => {
    const height = 17;
    const area = glass.areaBetween(SURFACE - height, SURFACE);
    const fresh = { ...target(area), startHeight: height };
    const aged = { ...fresh, age: 1 };
    const sim = new FoamSim(glass, 134, 46);
    settle(sim, fresh);
    const initial = sim.count;
    sim.setTarget(aged);
    expect(sim.settled).toBe(false);
    settle(sim, aged);
    expect(sim.area()).toBeCloseTo(area, 2);
    expect(Math.abs(sim.headTop() - SURFACE + height)).toBeLessThan(3);
    expect(sim.spilledArea()).toBe(0);
    const ratio = Math.sqrt(initial / sim.count);
    expect(Math.abs(ratio - foamCellScale(1))).toBeLessThan(.12);
    const cells = sim.count;
    sim.setTarget(aged);
    expect(sim.settled).toBe(true);
    run(sim, 2);
    expect(sim.count).toBe(cells);

    const restored = new FoamSim(glass, 134, 46);
    restored.setTarget(aged);
    expect(Math.sqrt(initial / restored.count)).toBeCloseTo(foamCellScale(1), 2);
    expect(restored.area()).toBeCloseTo(area, 2);
  });

  it("merges touching films, never two neighbours separated by air", () => {
    const after = (spacing: number) => {
      const sim = new FoamSim(glass, 134, 3);
      const area = 3 * Math.PI / FOAM_PACKING;
      sim.setTarget(target(area));
      sim.count = 3;
      sim.goalArea = area;
      for (let i = 0; i < sim.count; i++) {
        sim.inside[i] = 1;
        sim.r[i] = sim.rest[i] = 1;
        sim.x[i] = 40 + spacing * i;
        sim.y[i] = SURFACE - 1;
      }
      sim.setTarget(target(area, 0, 1));
      sim.step();
      expect(sim.area()).toBeCloseTo(area, 5);
      return [...sim.rest.slice(0, sim.count)].filter(r => r > 0).length;
    };
    expect(after(1.9)).toBe(2);
    expect(after(2.55)).toBe(3);
  });

  it("settles on the last fraction of a cell during drainage and fresh nucleation", () => {
    for (const prior of [0, 200]) {
      const sim = new FoamSim(glass, 134, 1);
      if (prior) settle(sim, target(prior));
      for (const area of [1.1, .5, 0]) {
        settle(sim, target(area, 0, 1));
        expect(sim.area()).toBeCloseTo(area, 4);
        expect(sim.count).toBe(area ? 1 : 0);
      }
    }
  });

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

describe("flow through the opening", () => {
  // Only the neck changes. Keep the same body, waterline, arrival time,
  // excess area and random sequence in both runs.
  const bottle = (d: number) => glassProfile({
    inner: `M ${50 - d / 2} 8 L ${50 - d / 2} 32 L 26 48 L 26 127 L 74 127 L 74 48 L ${50 + d / 2} 32 L ${50 + d / 2} 8 Z`,
  });
  const surfaceY = 50;

  it("a faster plug climbs higher before spilling and coming to rest", () => {
    function emerge(d: number, exitSpeed: number) {
      const glass = bottle(d);
      const sim = new FoamSim(glass, 134, 3);
      const full = glass.areaBetween(glass.rimY, surfaceY);
      const plan = { ...target(full, 930), surfaceY, exitSpeed };
      let peak = 0;
      for (let frame = 0; frame < 120; frame += 1) {
        sim.setTarget(plan); // repeated screen updates must not refuel it
        sim.step();
        // A whole head, not a single stray bubble.
        if (frame % 4 === 0) peak = Math.max(peak, glass.rimY - sim.headTop());
      }
      return { peak, sim, full };
    }

    // Twice the diameter at equal volumetric flow gives a quarter the speed.
    const narrow = emerge(12, 120);
    const wide = emerge(24, 30);
    expect(narrow.peak).toBeGreaterThan(wide.peak + 12);
    expect(wide.sim.spilledArea()).toBeGreaterThan(300);
    // Changing only the flow in the same bottle also changes its trajectory.
    expect(narrow.peak).toBeGreaterThan(emerge(12, 30).peak + 12);
    const { sim, full } = narrow;
    run(sim, 14);
    expect(sim.settled).toBe(true);
    expect(sim.count).toBeLessThanOrEqual(MAX_FOAM_BUBBLES);
    expect(sim.headTop()).toBeGreaterThan(sim.glass.rimY - 7);
    expect(Math.abs(sim.area() - (full + 930))).toBeLessThan(30);
    expect(Math.abs(sim.spilledArea() - 930)).toBeLessThan(100);

    // At a smaller but still positive overflow, the head remains at the
    // rim. The old pile must shrink before the inside is hollowed out.
    sim.setTarget({ ...target(full, 250), surfaceY, exitSpeed: 120 });
    run(sim, 15);
    expect(sim.settled).toBe(true);
    expect(Math.abs(sim.headTop() - sim.glass.rimY)).toBeLessThan(7);
    expect(Math.abs(sim.spilledArea() - 250)).toBeLessThan(100);

    // A changed split matters even at constant total area. On closure,
    // old spill should neither hang in the air nor be reinjected.
    sim.setTarget({ ...target(full + 250), surfaceY });
    expect(sim.settled).toBe(false);
    expect(sim.spilledArea()).toBe(0);
    expect(sim.goalArea).toBeLessThan(full + 100);
  }, 30_000);

  it("a drainage reading during the first tenth of a second leaves the crest time to rise", () => {
    const glass = bottle(12);
    const sim = new FoamSim(glass, 134, 3);
    const plan = { ...target(glass.areaBetween(glass.rimY, surfaceY), 930),
      surfaceY, exitSpeed: 120, pulseArea: 930 };
    sim.setTarget(plan);
    run(sim, .09);
    expect(sim.spilledArea()).toBe(0);
    let peak = 0;
    for (let frame = 0; frame < 150; frame++) {
      sim.setTarget({ ...plan, spillArea: 926, pulseArea: 926 });
      sim.step();
      peak = Math.max(peak, glass.rimY - sim.headTop());
    }
    expect(peak).toBeGreaterThan(20);
  });

  it("finishes a burst on slow frames even when the wall-clock effect expires before the rim", () => {
    const glass = bottle(12);
    const still = { ...target(glass.areaBetween(glass.rimY, surfaceY), 930),
      surfaceY, exitSpeed: 0, pulseArea: 0 };
    const burst = { ...still, exitSpeed: 120, pulseArea: 930, riseSeconds: .88 };
    const peak = (liveFrames: number) => {
      const sim = new FoamSim(glass, 134, 3);
      let height = 0;
      for (let frame = 0; frame < 150; frame++) {
        sim.setTarget(frame < liveFrames ? burst : still);
        sim.step();
        height = Math.max(height, glass.rimY - sim.headTop());
      }
      return height;
    };
    const full = peak(150);
    expect(full).toBeGreaterThan(20);
    expect(peak(10)).toBeCloseTo(full, 5);
    expect(peak(0)).toBeLessThan(full - 12);
  }, 30_000);

  it("a settled pool does not sap the next pulse's momentum", () => {
    const peak = (old: number) => {
      const glass = bottle(12);
      const sim = new FoamSim(glass, 134, 3);
      const head = { ...target(glass.areaBetween(glass.rimY, surfaceY), old), surfaceY };
      sim.setTarget(head);
      for (let frame = 0; frame < 960 && !sim.settled; frame++) sim.step();
      expect(sim.settled).toBe(true);
      const next = { ...head, spillArea: old + 480, pulseArea: 480, exitSpeed: 103 };
      let height = 0;
      for (let frame = 0; frame < 150; frame++) {
        sim.setTarget(next);
        sim.step();
        height = Math.max(height, glass.rimY - sim.headTop());
      }
      return height;
    };
    const first = peak(0);
    expect(first).toBeGreaterThan(20);
    // Packing differs with the bubble budget, but a second jet of the
    // same speed and area should reach roughly the same height.
    expect(Math.abs(peak(930) - first)).toBeLessThan(6);
  }, 30_000);

  it("restarts the same eruption once per replay even when the target is unchanged", () => {
    const glass = bottle(12);
    const plan = { ...target(glass.areaBetween(glass.rimY, surfaceY), 930), surfaceY, exitSpeed: 120 };
    const first = new FoamSim(glass, 134, 7);
    first.setTarget(plan);
    run(first, 2);
    expect(first.spilledArea()).toBeGreaterThan(0);
    expect(first.forReplay(undefined)).toBe(first);

    const replay = first.forReplay(1);
    expect(replay.count).toBe(0);
    replay.setTarget(plan);
    run(replay, 2);
    expect(replay.headTop()).toBe(first.headTop());
    expect(replay.spilledArea()).toBe(first.spilledArea());
    expect(replay.forReplay(1)).toBe(replay);
    expect(replay.forReplay(undefined)).toBe(replay);
    expect(replay.forReplay(2).count).toBe(0);
  });

  it("keeps a full head behind the rim when there is no outlet", () => {
    const glass = bottle(12);
    const sim = new FoamSim(glass, 134, 3);
    const full = glass.areaBetween(glass.rimY, surfaceY);
    sim.setTarget({ ...target(full), surfaceY, exitSpeed: 135 });
    run(sim, 5);
    expect(sim.count).toBeGreaterThan(0);
    expect(sim.spilledArea()).toBe(0);
    for (let i = 0; i < sim.count; i += 1) {
      expect(sim.y[i]! - sim.r[i]!).toBeGreaterThanOrEqual(glass.rimY - 1e-5);
    }
    // A sealed vessel with liquid up to the lid has no visible headspace.
    sim.setTarget({ ...target(full), surfaceY: glass.rimY });
    sim.step();
    expect(sim.count).toBe(0);
  });

  it("can draw and settle even a final trace smaller than one ordinary bubble", () => {
    const sim = new FoamSim(bottle(12), 134, 3);
    sim.setTarget({ ...target(0.7), surfaceY, riseSeconds: 2.4 });
    run(sim, 4);
    expect(sim.count).toBe(1);
    expect(sim.area()).toBeCloseTo(0.7, 4);
    expect(sim.settled).toBe(true);
  });
});

it("the two starter flasks turn the same excess into different moving crests", () => {
  const peak = (label: string) => {
    const g = KINDS[label]!;
    const glass = profileFor(g);
    const surface = g.by - g.fh * g.volumeToHeight(.11 / g.fullAtL);
    const plan = foamTarget({
      liquidLiters: .11, volumeLiters: 1.03, overflowLiters: .89, productionSeconds: 1,
      srgb: [245, 245, 245], ageSeconds: 0,
    }, g, glass, surface)!;
    const sim = new FoamSim(glass, 134, 3);
    sim.setTarget(plan);
    let lift = 0;
    for (let frame = 0; frame < 180; frame += 1) {
      sim.step();
      lift = Math.max(lift, glass.rimY - sim.headTop());
    }
    expect(sim.spilledArea()).toBeGreaterThan(0);
    return lift;
  };
  expect(peak("flask")).toBeGreaterThan(peak("wide_flask") + 5);
}, 30_000);
