import { describe, expect, it } from "vitest";
import { KINDS } from "../glassware";
import { VesselParticles } from "./fxParticles";
import { flamePlan, foamTarget, FULL_SPILL_AREA, gasSource, grainFall, parseColour, vapourPlan, type FxPlan } from "./fxPlan";
import { profileFor } from "./glassProfile";

const beaker = KINDS.beaker!;
const glass = profileFor(beaker);
const steps = [0, 0.25, 0.5, 0.75, 1];
const rising = (values: number[]): boolean => values.every((v, i) => i === 0 || v > values[i - 1]!);

const foam = (volumeLiters: number, overflowLiters = 0, ageSeconds = 0) => foamTarget(
  { volumeLiters, overflowLiters, srgb: [245, 245, 245], liquidLiters: 0.05, halfLifeSeconds: 180, ageSeconds },
  beaker, glass, 110,
);
const quiet: FxPlan = {
  surfaceY: 60, floorY: 127, depositY: 127, liquidColour: [0.8, 0.9, 1],
  foam: null, gas: [], vapour: null, grains: [], flame: null, burst: null,
};

describe("every picture is a function of an engine number", () => {
  it("a refill and a first pour at equal flow have the same outlet speed", () => {
    for (const g of Object.values(KINDS)) {
      const plan = (overflowLiters: number, addedLiters: number) => foamTarget({
        liquidLiters: .1, volumeLiters: g.fullAtL + overflowLiters, overflowLiters, addedLiters,
        productionSeconds: 2, srgb: [245, 245, 245], ageSeconds: 0,
      }, g, profileFor(g), 110)!;
      const fresh = plan(.2, .2);
      const old = plan(.7, 0);
      const repeat = plan(.9, .2);
      expect(repeat.exitSpeed).toBe(fresh.exitSpeed);
      expect(repeat.exitSpeed).toBeGreaterThan(0);
      expect(old.exitSpeed).toBe(0);
      expect(old.pulseArea).toBe(0);
      expect(repeat.pulseArea).toBeCloseTo(repeat.spillArea - old.spillArea, 8);
      expect(repeat.pulseArea).toBeLessThan(fresh.pulseArea!);
    }
  });

  it("foam area rises with foam volume; overflow fills the glass and spills in order", () => {
    const unit = beaker.fullAtL / 10;
    expect(rising([1, 2, 4, 6].map((n) => foam(n * unit)!.insideArea))).toBe(true);
    expect(foam(unit)!.spillArea).toBe(0);
    const over = [0.05, 0.4, 2].map((l) => foam(beaker.fullAtL, l)!);
    expect(rising(over.map((o) => o.spillArea))).toBe(true);
    expect(over.every((o) => o.insideArea === glass.areaBetween(glass.rimY, 110))).toBe(true);
    expect(foam(9, 1e6)!.spillArea).toBeLessThanOrEqual(FULL_SPILL_AREA);
  });

  it("no foam volume is no foam", () => expect(foam(0)).toBeNull());

  it("foam ages against the engine's half-life and no further than one", () => {
    expect([0, 90, 180, 900].map((s) => foam(0.05, 0, s)!.age)).toEqual([0, 0.5, 1, 1]);
  });

  it("gas, vapour and flame grow with their magnitude and stay bounded", () => {
    expect(rising(steps.map((m) => gasSource("fizz", m, 1).perSecond))).toBe(true);
    expect(rising(steps.map((m) => gasSource("boil", m, 1).radius))).toBe(true);
    expect(gasSource("fizz", 0.5, 0.5).perSecond).toBeCloseTo(gasSource("fizz", 0.5, 1).perSecond * 2, 5);
    expect(gasSource("fizz", 9, 0).perSecond).toBeLessThanOrEqual(260);
    expect(rising(steps.map((m) => vapourPlan(m, false).reach))).toBe(true);
    expect(rising(steps.map((m) => vapourPlan(m, false).perSecond))).toBe(true);
    expect(rising(steps.map((m) => flamePlan(m, [1, 0.5, 0], 1, glass, 90).height))).toBe(true);
    expect(flamePlan(1, [1, 0.5, 0], 1, glass, 90).halfWidth).toBeLessThanOrEqual((glass.rimRight - glass.rimLeft) / 2);
  });

  it("falling solid is counted from the deposit's own particle count", () => {
    const fall = (count: number) => grainFall(1, { count, radiusScale: 1 }, [1, 1, 1], false).count;
    expect(fall(0)).toBe(0);
    expect(fall(8)).toBe(2 * fall(4));
  });

  it("reads the colours the bench writes and falls back on the ones it cannot", () => {
    expect(parseColour("#ff0000", [0, 0, 0])).toEqual([1, 0, 0]);
    expect(parseColour("#0f0", [0, 0, 0])).toEqual([0, 1, 0]);
    expect(parseColour("rgb(0, 0, 255)", [0, 0, 0])).toEqual([0, 0, 1]);
    expect(parseColour("var(--ink)", [0.1, 0.2, 0.3])).toEqual([0.1, 0.2, 0.3]);
  });
});

describe("what moves is what the plan ordered", () => {
  const play = (plan: FxPlan, seconds: number, seed = 1): VesselParticles => {
    const p = new VesselParticles(glass, 134, seed);
    for (let i = 0; i < seconds * 60; i += 1) p.step(plan, 1 / 60);
    return p;
  };

  it("an empty plan moves nothing", () => {
    const p = play(quiet, 1);
    expect(p.idle).toBe(true);
    expect(p.bubbles.length + p.puffs.length + p.grains.length + p.fragments.length).toBe(0);
  });

  it("a faster source has more bubbles in the liquid, all of them in the glass", () => {
    const at = (m: number) => play({ ...quiet, gas: [gasSource("fizz", m, 1)] }, 3);
    const [slow, fast] = [at(0.1), at(1)];
    expect(fast!.bubbles.length).toBeGreaterThan(slow!.bubbles.length);
    for (const b of fast!.bubbles) {
      expect(b.x).toBeGreaterThan(glass.left(b.y) - 1);
      expect(b.x).toBeLessThan(glass.right(b.y) + 1);
    }
  });

  it("gas stops when the engine's gas stops", () => {
    const p = play({ ...quiet, gas: [gasSource("fizz", 1, 1)] }, 2);
    for (let i = 0; i < 60 * 12; i += 1) p.step(quiet, 1 / 60);
    expect(p.bubbles.length).toBe(0);
    expect(p.idle).toBe(true);
  });

  it("a fall and a burst are each released once, however long the plan stands", () => {
    const plan: FxPlan = { ...quiet, grains: [grainFall(5, { count: 4, radiusScale: 1 }, [1, 1, 1], false)], burst: { at: 9, magnitude: 0.5 } };
    const p = new VesselParticles(glass, 134, 1);
    let shards = 0;
    let released = 0;
    for (let i = 0; i < 60 * 12; i += 1) {
      p.step(plan, 1 / 60);
      shards = Math.max(shards, p.fragments.length);
      released = Math.max(released, p.grains.length);
    }
    expect(released).toBeGreaterThan(0);
    expect(released).toBeLessThanOrEqual(4 * 34);
    expect(shards).toBeGreaterThan(0);
    expect(p.fragments.length).toBe(0);
  });
});

it("computes the actual headroom before mapping a fill to drawing area", () => {
  for (const g of Object.values(KINDS)) {
    const glass = profileFor(g);
    const surface = g.by - g.fh * g.volumeToHeight(0.35);
    const plan = foamTarget({
      volumeLiters: g.fullAtL * 0.4, overflowLiters: 0,
      srgb: [255, 255, 255], liquidLiters: g.fullAtL * 0.35, ageSeconds: 0,
    }, g, glass, surface)!;
    expect(plan.insideArea).toBeCloseTo(glass.areaBetween(g.by - g.fh * g.volumeToHeight(0.75), surface), 6);
    expect(plan.exitSpeed).toBe(0);
    expect(plan.spillArea).toBe(0);
  }
});
