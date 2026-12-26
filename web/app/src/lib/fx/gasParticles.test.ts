import { describe, expect, it } from "vitest";
import { KINDS } from "../glassware";
import { VesselParticles } from "./fxParticles";
import { gasSource, grainFall, type FxPlan } from "./fxPlan";
import { profileFor, type GlassProfile } from "./glassProfile";
import { SPRITE, SPRITE_FLOATS, SpriteBatch } from "./spriteBatch";
import { riseSpeed } from "./wetProfile";

const dt = 1 / 60;
const planAt = (glass: GlassProfile, surfaceY: number): FxPlan => ({
  surfaceY, floorY: glass.floorY, depositY: glass.floorY, liquidColour: [.8, .9, 1],
  foam: null, gas: [], vapour: null, grains: [], flame: null, burst: null,
});

/** Sample the rotating ellipse the vertex shader actually draws, including
 * the wider axis of a flattened bubble or a spreading surface ripple. */
function clearance(batch: SpriteBatch, glass: GlassProfile, plan: FxPlan, top = glass.rimY) {
  const { data } = batch;
  let gap = Infinity;
  for (let i = 0; i < batch.count * SPRITE_FLOATS; i += SPRITE_FLOATS) {
    const r = data[i + 2]!, angle = data[i + 3]!, aspect = data[i + 11]!;
    const c = Math.cos(angle), s = Math.sin(angle);
    for (let n = 0; n < 24; n++) {
      const u = Math.cos(n * Math.PI / 12) * r * aspect, v = Math.sin(n * Math.PI / 12) * r;
      const x = data[i]! + c * u - s * v, y = data[i + 1]! + s * u + c * v;
      gap = Math.min(gap, x - glass.left(y), glass.right(y) - x, y - top, plan.depositY - y);
    }
  }
  return gap;
}

describe("gas crossing the liquid", () => {
  it("keeps all four sources inside every glass when the deposit and waterline move", () => {
    const batch = new SpriteBatch();
    for (const [kind, geometry] of Object.entries(KINDS)) {
      const glass = profileFor(geometry);
      const particles = new VesselParticles(glass, 134, 5);
      const plan = planAt(glass, glass.rimY + 1);
      plan.gas = [
        gasSource("boil", 1, 1), gasSource("fizz", .8, 3),
        gasSource("ferment", .5, 1), gasSource("electrode", .7, 3, geometry.ix + 2),
      ];
      let minimumGap = Infinity;
      for (let tick = 0; tick < 240; tick++) {
        if (tick === 65) plan.depositY -= geometry.fh * .18;
        if (tick === 120) plan.surfaceY = plan.depositY - 2.2;
        if (tick === 145) plan.surfaceY = glass.rimY;
        if (tick === 180) plan.depositY = glass.floorY;
        particles.step(plan, dt);
        if (tick % 4) continue;
        batch.clear();
        particles.drawInside(batch, plan);
        minimumGap = Math.min(minimumGap, clearance(batch, glass, plan));
      }
      expect(minimumGap, kind).toBeGreaterThan(-.0001);
      expect(particles.surfaced, kind).toBeGreaterThan(0);
    }
  });

  it("does not bank gas while dry or transfer a fractional bead to a new source", () => {
    const glass = profileFor(KINDS.tube!);
    const particles = new VesselParticles(glass, 134);
    const plan = planAt(glass, 90);
    const half = { ...gasSource("boil", .8, 1), perSecond: 30 };
    plan.gas = [half];
    particles.step(plan, dt);
    plan.gas = [];
    particles.step(plan, dt);
    plan.gas = [half];
    particles.step(plan, dt);
    expect(particles.bubbles).toHaveLength(0);
    particles.step(plan, dt);
    expect(particles.bubbles[0]!.held).toBeGreaterThan(0);
    plan.depositY = plan.surfaceY;
    for (let i = 0; i < 17; i++) particles.step(plan, dt);
    expect(particles.idle).toBe(true);
    expect(particles.surfaced).toBe(0);
    plan.depositY = glass.floorY;
    particles.step(plan, dt);
    expect(particles.bubbles).toHaveLength(0);
  });

  it("takes a dome and its ripple into a new neck, then absorbs the ripple under foam", () => {
    const glass = profileFor(KINDS.flask!);
    const particles = new VesselParticles(glass, 134);
    const batch = new SpriteBatch();
    const plan = planAt(glass, 104);
    plan.gas = [{ ...gasSource("boil", 1, 1), perSecond: 60 }];
    particles.step(plan, dt);
    plan.gas = [];
    for (let n = 0; n < 120 && particles.bubbles[0]!.dome < 0; n++) particles.step(plan, dt);
    expect(particles.bubbles[0]!.dome).toBeGreaterThan(0);
    const bubble = particles.bubbles[0]!;
    const offset = bubble.y - plan.surfaceY;
    expect(offset).toBeGreaterThan(0);
    plan.surfaceY = 20;
    particles.step(plan, dt);
    expect(bubble.y - plan.surfaceY).toBeCloseTo(offset - riseSpeed(bubble.r) * dt, 5);
    for (let n = 0; n < 3; n++) particles.step(plan, dt);
    expect(particles.bubbles[0]!.y).toBeLessThan(21);
    for (let n = 0; n < 60 && !particles.surfaced; n++) particles.step(plan, dt);
    expect(particles.surfaced).toBe(1);
    plan.surfaceY = 30;
    particles.step(plan, dt);
    particles.drawInside(batch, plan);
    expect(batch.count).toBe(1);
    expect(batch.data[8]).toBe(SPRITE.ring);
    expect(batch.data[1]).toBeGreaterThan(27);
    expect(clearance(batch, glass, plan)).toBeGreaterThan(-.0001);
    plan.foam = { surfaceY: 30, insideArea: 60, spillArea: 0, riseSeconds: .6, age: 0, tint: [1, 1, 1] };
    particles.step(plan, dt);
    expect(particles.idle).toBe(true);
  });

  it("preserves the source rate under a lid without surface domes or rings", () => {
    const glass = profileFor(KINDS.tube!);
    const particles = new VesselParticles(glass, 134);
    const batch = new SpriteBatch();
    const plan = planAt(glass, 105);
    plan.gas = [{ ...gasSource("boil", 1, 1), perSecond: 60 }];
    plan.covered = true;
    for (let frame = 0; frame < 120; frame++) {
      particles.step(plan, dt);
      expect(particles.bubbles.every(b => b.dome < 0)).toBe(true);
      batch.clear();
      particles.drawInside(batch, plan);
      expect(batch.count).toBe(particles.bubbles.length);
    }
    expect(particles.surfaced).toBeGreaterThan(0);
    expect(particles.surfaced + particles.bubbles.length).toBe(120);
  });
});

describe("solid falling through liquid", () => {
  it("keeps precipitate and haze in the liquid, including when a settled bed moves", () => {
    const glass = profileFor(KINDS.tube!);
    const plan = planAt(glass, 103);
    plan.grains = [grainFall(1, { count: 2, radiusScale: 2 }, [.9, .8, .2], false)];
    const particles = new VesselParticles(glass, 134);
    const batch = new SpriteBatch();
    let seenCloud = false;
    for (let frame = 0; frame < 104; frame++) {
      if (frame === 80) plan.depositY = 117;
      if (frame === 90) plan.depositY = 125;
      particles.step(plan, dt);
      batch.clear();
      particles.drawInside(batch, plan);
      expect(clearance(batch, glass, plan, plan.surfaceY)).toBeGreaterThan(-.0001);
      seenCloud ||= batch.count > 0 && batch.data[8] === SPRITE.vapour;
      if (frame >= 80) {
        const resting = particles.grains.filter(g => g.rest);
        expect(resting.length).toBeGreaterThan(0);
        expect(resting.every(g => Math.abs(g.y + g.r - plan.depositY) < .001)).toBe(true);
      }
    }
    expect(seenCloud).toBe(true);
    plan.surfaceY = plan.floorY;
    particles.step(plan, dt);
    expect(particles.idle).toBe(true);
  });

  it("does not produce a cloud for zero particles", () => {
    const glass = profileFor(KINDS.beaker!);
    const particles = new VesselParticles(glass, 134);
    const plan = planAt(glass, 60);
    plan.grains = [grainFall(1, { count: 0, radiusScale: 1 }, [1, 1, 1], false)];
    particles.step(plan, dt);
    expect(particles.idle).toBe(true);
  });
});
