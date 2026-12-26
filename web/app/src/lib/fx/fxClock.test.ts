import { describe, expect, it } from "vitest";
import { FxClock } from "./fxClock";
import { FoamSim } from "./foamSim";
import { glassProfile } from "./glassProfile";

describe("vessel animation pacing", () => {
  it("reaches the same seeded foam at 10, 11, 24, 60 and 144 frames per second", () => {
    const glass = glassProfile({ inner: "M 43 8 L 43 32 L 26 48 L 26 110 L 74 110 L 74 48 L 57 32 L 57 8 Z" });
    const run = (fps: number) => {
      const foam = new FoamSim(glass, 118, 5);
      foam.setTarget({
        surfaceY: 50, insideArea: glass.areaBetween(8, 50), spillArea: 930,
        exitSpeed: 105, age: 0, riseSeconds: 0.6,
      });
      const clock = new FxClock();
      for (let frame = 0; frame <= fps; frame += 1) {
        clock.advance(1000 * frame / fps, () => foam.step(), () => 0);
      }
      return { time: foam.time, count: foam.count, top: foam.headTop(), spill: foam.spilledArea() };
    };
    const reference = run(60);
    expect(reference.time).toBeCloseTo(61 / 60);
    expect(reference.count).toBeGreaterThan(0);
    for (const fps of [10, 11, 24, 144]) expect(run(fps)).toEqual(reference);
  });

  it("limits both catch-up after sleep and time spent on a costly solve", () => {
    const clock = new FxClock();
    let cpu = 0;
    const time = () => cpu;
    expect(clock.advance(0, () => {}, time)).toBe(1);
    expect(clock.advance(60_000, () => {}, time)).toBe(6);
    expect(clock.advance(60_008, () => {}, time)).toBe(0);
    expect(clock.advance(60_100, () => { cpu += 7; }, time)).toBe(2);
    expect(clock.advance(60_105, () => { cpu += 20; }, time)).toBe(1);
    clock.reset();
    expect(clock.advance(90_000, () => {}, time)).toBe(1);
  });

  it("keeps solving through expensive paints, then recovers detail", () => {
    const clock = new FxClock();
    let ticks = 0;
    let paints = 0;
    const frame = (ms: number) => clock.advance(ms, () => { ticks += 1; }, () => 0);
    for (let ms = 0; ms <= 5000; ms += 50) {
      frame(ms);
      if (clock.paintDue(ms)) {
        paints += 1;
        clock.painted(ms, ms + 40);
      }
    }
    expect(ticks).toBe(301);
    expect(paints).toBeGreaterThan(45);
    expect(paints).toBeLessThan(101);
    expect(clock.relief).toBe(4);
    expect(clock.paintDue(5100)).toBe(true);
    for (let i = 0; i <= 240; i += 1) {
      const ms = 5100 + 1000 * i / 60;
      frame(ms);
      expect(clock.paintDue(ms)).toBe(true);
      clock.painted(ms, ms + 3);
    }
    expect(clock.relief).toBe(0);
  });

  it("does not throttle a cheap paint on a slow display or delay the next replay", () => {
    const clock = new FxClock();
    for (let ms = 0; ms < 3000; ms += 50) {
      clock.advance(ms, () => {}, () => 0);
      expect(clock.paintDue(ms)).toBe(true);
      clock.painted(ms, ms + 6);
    }
    clock.painted(3000, 3040);
    expect(clock.paintDue(3041)).toBe(false);
    clock.reset();
    expect(clock.paintDue(3041)).toBe(true);
    expect(clock.relief).toBe(0);
  });
});
