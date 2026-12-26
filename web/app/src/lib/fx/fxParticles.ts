/**
 * Everything on the stage that is not foam: gas crossing a liquid, vapour
 * leaving it, solid coming out of it, and a vessel coming apart.
 *
 * Each population is driven by a `FxPlan`, which is where the engine's
 * numbers become rates and sizes. This module only moves what the plan
 * orders. Fixed step, seeded generator: the same ledger draws the same run.
 */

import { mulberry32 } from "../random";
import type { FxPlan, GasSource, Rgb, VapourPlan } from "./fxPlan";
import type { GlassProfile } from "./glassProfile";
import { vapourPoint } from "./vapourPath";
import { SPRITE, type SpriteBatch } from "./spriteBatch";
import { corridor, immersedDisc, riseSpeed } from "./wetProfile";

export const MAX_GAS_BUBBLES = 620;
const MAX_PUFFS = 90;
const MAX_GRAINS = 420;

interface GasBubble {
  x: number; y: number; r: number; rest: number;
  seed: number; phase: number; wobble: number;
  /** Seconds left clinging to its nucleation site. */
  held: number;
  /** Seconds left as a dome on the surface; negative while submerged. */
  dome: number;
  /** Centre below the moving interface while the dome is emerging. */
  domeDepth: number;
}
interface Puff {
  x: number; y: number; size: number; age: number; life: number; seed: number;
  lane: number; sourceY: number; arrival: number; plan: VapourPlan;
}
interface Haze { x: number; y: number; size: number; age: number; life: number; seed: number; colour: Rgb }
interface Grain { x: number; y: number; r: number; sink: number; seed: number; rot: number; spin: number; born: number; fade: number; colour: Rgb; dissolve: number; rest: boolean }
interface Fragment { x: number; y: number; vx: number; vy: number; r: number; rot: number; spin: number; seed: number; age: number; life: number; drop: boolean; aspect: number }
interface Mark { x: number; r: number; age: number }

function bubbleAspect(b: GasBubble): number {
  return b.dome >= 0 ? 1.1 : 1 + b.wobble * (.34 + .08 * Math.sin(b.phase * 2.1));
}

/** Leave room for the widest part of the rotating sprite. Rotation
 * preserves the major radius even when a boiling bubble flattens. */
function fitBubble(glass: GlassProfile, b: GasBubble, surface: number, bed: number): void {
  const scale = Math.sqrt(bubbleAspect(b));
  const reach = Math.min(b.r * scale, (bed - surface) * .5);
  const y = b.dome >= 0 ? surface + Math.max(-.25 * reach, Math.min(reach, b.domeDepth)) : b.y;
  const fit = immersedDisc(glass, b.x, y, reach, glass.rimY, bed);
  b.x = fit.x;
  b.y = fit.y;
  b.r = fit.radius / scale;
  if (b.dome >= 0) b.domeDepth = b.y - surface;
}

export class VesselParticles {
  readonly bubbles: GasBubble[] = [];
  readonly puffs: Puff[] = [];
  readonly grains: Grain[] = [];
  private readonly haze: Haze[] = [];
  readonly fragments: Fragment[] = [];
  private readonly marks: Mark[] = [];
  private readonly rand: () => number;
  private readonly owed = new Map<string, number>();
  private vapourOwed = 0;
  private seenGrains = new Set<number>();
  private burstAt = -1;
  private burstAge = 9;
  private burstMagnitude = 0;
  private stirred = 0;
  time = 0;
  /** Bubbles that reached the surface since construction; for the tests. */
  surfaced = 0;

  constructor(readonly glass: GlassProfile, public benchY: number, seed = 1) {
    this.rand = mulberry32(seed ^ 0x5bd1e995);
  }

  get idle(): boolean {
    return this.bubbles.length === 0 && this.puffs.length === 0 && this.grains.length === 0 && this.haze.length === 0
      && this.fragments.length === 0 && this.marks.length === 0 && this.burstAge > 0.7;
  }

  private between(a: number, b: number): number {
    return a + (b - a) * this.rand();
  }

  private bear(source: GasSource, surface: number, bed: number): void {
    const { glass } = this;
    // Gas comes off fixed sites — scratches, grains, an electrode — so the
    // beads climb in trains instead of appearing anywhere at random.
    const site = Math.floor(this.rand() * source.sites);
    const spot = mulberry32((site + 1) * 7919 + source.kind.length * 104729);
    const wall = source.kind === "fizz" && spot() < 0.28;
    const depth = bed - surface;
    let y = bed - 0.6 - (wall ? spot() * (depth - .6) * .8 : 0);
    const l = glass.left(y) + 0.8;
    const r = glass.right(y) - 0.8;
    let x = wall ? (spot() < 0.5 ? l : r) : l + spot() * (r - l);
    if (source.at !== undefined) {
      x = source.at + (spot() - 0.5) * 3.4;
      y = surface + depth * (0.25 + 0.65 * spot());
    }
    const rest = source.radius * (0.55 + 0.9 * this.rand() ** 1.6);
    this.bubbles.push({
      x, y, r: 0.12, rest, seed: this.rand(), phase: this.rand() * 6.28, wobble: 0,
      held: source.kind === "boil" ? this.between(0.03, 0.12) : this.between(0.08, 0.38),
      dome: -1, domeDepth: 0,
    });
  }

  private emit(plan: FxPlan, dt: number, surface: number, bed: number): void {
    if (surface < bed - 2 && !plan.burst && plan.gas.length) {
      // Fractional credits belong to one continuous source. A stopped
      // source cannot lend its last fraction to a later reaction.
      for (const key of this.owed.keys()) {
        if (!plan.gas.some(s => s.kind + s.at === key)) this.owed.delete(key);
      }
      for (const source of plan.gas) {
        let owed = (this.owed.get(source.kind + source.at) ?? 0) + source.perSecond * dt;
        while (owed >= 1) {
          owed -= 1;
          if (this.bubbles.length < MAX_GAS_BUBBLES) this.bear(source, surface, bed);
        }
        this.owed.set(source.kind + source.at, owed);
      }
    } else this.owed.clear();
    const vapour = plan.vapour;
    if (vapour && !plan.covered && !plan.burst) {
      this.vapourOwed += vapour.perSecond * dt;
      while (this.vapourOwed >= 1) {
        this.vapourOwed -= 1;
        if (this.puffs.length >= MAX_PUFFS) continue;
        const sourceY = Math.max(this.glass.rimY, Math.min(surface, bed) - 1);
        const arrival = (sourceY - this.glass.rimY) / this.between(79, 112);
        const life = arrival + (vapour.cold ? this.between(2, 2.8) : this.between(1.2, 2));
        this.puffs.push({ x: 50, y: sourceY, size: 0, age: 0, life, lane: this.between(-1, 1),
          seed: this.rand(), sourceY, arrival, plan: vapour });
      }
    } else this.vapourOwed = 0;
    for (const fall of plan.grains) {
      if (this.seenGrains.has(fall.at)) continue;
      this.seenGrains.add(fall.at);
      const depth = bed - surface;
      if (depth < 3 || fall.count <= 0) continue;
      this.stirred = 1;
      if (!fall.dissolving) {
        // New solid is finest where it forms: a milky front that thins as
        // the grains grow out of it and fall.
        const clouds = Math.round(6 + fall.count / 40);
        for (let i = 0; i < clouds; i += 1) {
          const y = surface + depth * (0.05 + 0.75 * this.rand());
          this.haze.push({
            x: this.between(this.glass.left(y) + 4, this.glass.right(y) - 4), y,
            size: this.between(8, 15), age: -this.rand() * 0.5, life: this.between(2.2, 3.8), seed: this.rand(), colour: fall.colour,
          });
        }
      }
      const count = Math.min(fall.count, MAX_GRAINS - this.grains.length);
      for (let i = 0; i < count; i += 1) {
        const y = fall.dissolving
          ? surface + depth * 0.08 * this.rand()
          : surface + depth * (0.04 + 0.72 * this.rand() ** 1.4);
        const l = this.glass.left(y) + 1;
        const r = this.glass.right(y) - 1;
        const size = fall.radius * (0.55 + 0.9 * this.rand());
        this.grains.push({
          x: fall.dissolving ? 50 + (this.rand() - 0.5) * (r - l) * 0.5 : this.between(l, r),
          y, r: size, sink: (7 + 11 * Math.sqrt(size)) * (fall.dissolving ? 1.7 : 1),
          seed: this.rand(), rot: this.rand() * 6.28, spin: this.between(-2.4, 2.4),
          born: -this.rand() * (fall.dissolving ? 0.7 : 1.1), fade: 1, colour: fall.colour,
          dissolve: fall.dissolving ? this.between(0.25, 0.6) : 0, rest: false,
        });
      }
    }
    if (plan.burst && plan.burst.at !== this.burstAt) this.burst(plan);
  }

  private burst(plan: FxPlan): void {
    const { at, magnitude } = plan.burst!;
    this.burstAt = at;
    this.burstAge = 0;
    this.burstMagnitude = magnitude;
    this.bubbles.length = 0;
    const cy = (this.glass.rimY + this.glass.floorY) / 2 + 6;
    const fly = (drop: boolean, r: number, life: number): void => {
      const angle = this.rand() * Math.PI * 2;
      const speed = (34 + 88 * magnitude) * (0.35 + 0.8 * this.rand());
      const half = (this.glass.right(cy) - this.glass.left(cy)) / 2;
      this.fragments.push({
        x: 50 + Math.cos(angle) * half * this.rand(), y: cy + Math.sin(angle) * 34 * this.rand(),
        vx: Math.cos(angle) * speed, vy: Math.sin(angle) * speed * 0.8 - 34 - 40 * magnitude,
        r, rot: this.rand() * 6.28, spin: this.between(-14, 14), seed: this.rand(),
        age: 0, life, drop, aspect: drop ? 1 : this.between(0.55, 1.2),
      });
    };
    for (let i = 0; i < Math.round(14 + magnitude * 46); i += 1) {
      fly(false, 1.4 + 5.2 * this.rand() ** 2, this.between(1.1, 2.1));
    }
    if (plan.surfaceY < plan.floorY - 1) {
      for (let i = 0; i < Math.round(20 + magnitude * 70); i += 1) fly(true, 0.5 + 1.2 * this.rand() ** 2, this.between(0.7, 1.5));
    }
  }

  /** Decaying eddies left by whatever was poured in; what swirls the snow. */
  private eddy(x: number, y: number, surface: number, bed: number): [number, number] {
    const depth = Math.max(4, bed - surface);
    const u = ((x - 50) / 30) * Math.PI;
    const v = ((y - surface) / depth) * Math.PI;
    const s = this.stirred * 13;
    const t = this.time * 0.9;
    return [
      s * (Math.sin(u + t) * Math.cos(v) + 0.5 * Math.sin(2.3 * v - t * 1.7)),
      -s * (Math.cos(u + t) * Math.sin(v) + 0.4 * Math.cos(1.9 * u + t) * Math.sin(v)),
    ];
  }

  step(plan: FxPlan, dt: number): void {
    this.time += dt;
    this.stirred *= Math.exp(-dt * 0.75);
    this.burstAge += dt;
    const { glass } = this;
    const surface = Math.max(glass.rimY, plan.surfaceY);
    const bed = Math.min(glass.floorY, plan.floorY, plan.depositY);
    this.emit(plan, dt, surface, bed);

    if (surface >= bed) {
      this.haze.length = 0;
      this.grains.length = 0;
    }
    const obscured = plan.foam || plan.covered;
    if (surface >= bed || plan.burst) this.bubbles.length = 0;
    if (surface >= bed || plan.burst || obscured) this.marks.length = 0;
    for (let i = this.bubbles.length - 1; i >= 0; i -= 1) {
      const b = this.bubbles[i]!;
      if (b.dome >= 0) {
        b.dome -= dt;
        if (b.dome < 0 || obscured) {
          this.surfaced += 1;
          if (!obscured && b.r > 0.5) this.marks.push({ x: b.x, r: b.r, age: 0 });
          this.bubbles.splice(i, 1);
        } else {
          // A broad bubble takes several frames to rise through the
          // interface. Carry the remaining depth with a changing fill.
          b.domeDepth -= riseSpeed(b.r) * dt;
          b.wobble *= Math.exp(-dt * 18);
          fitBubble(glass, b, surface, bed);
        }
        continue;
      }
      if (b.y + b.r < surface) {
        // A withdrawal took the bead with it. Do not replay a pop at a
        // distant waterline, even while the old nucleation site is held.
        this.bubbles.splice(i, 1);
        continue;
      }
      if (b.held > 0) {
        b.held -= dt;
        b.r += (b.rest * 0.6 - b.r) * (1 - Math.exp(-dt * 9));
      } else {
        b.r += (b.rest - b.r) * (1 - Math.exp(-dt * 2.4));
        // Larger bubbles flatten, zigzag and climb faster.
        b.phase += dt * (7 + 5 / (0.4 + b.r));
        b.wobble = Math.min(1, b.r / 2.2);
        b.y -= riseSpeed(b.r) * dt;
        b.x += Math.cos(b.phase) * (2 + 7 * b.wobble) * dt;
      }
      if (b.y - b.r * Math.sqrt(bubbleAspect(b)) <= surface) {
        if (obscured) {
          this.surfaced += 1;
          this.bubbles.splice(i, 1);
          continue;
        }
        b.dome = this.between(0.05, 0.16 + 0.5 / (1 + b.r));
        b.domeDepth = b.y - surface;
      }
      fitBubble(glass, b, surface, bed);
    }

    for (let i = this.marks.length - 1; i >= 0; i -= 1) {
      const m = this.marks[i]!;
      m.age += dt;
      if (m.age > 0.34) this.marks.splice(i, 1);
    }

    for (let i = this.puffs.length - 1; i >= 0; i -= 1) {
      const p = this.puffs[i]!;
      if (p.age + dt >= p.life || (p.age < p.arrival && (plan.covered || plan.burst))) {
        this.puffs.splice(i, 1);
        continue;
      }
      p.age += dt;
      const u = (p.age - p.arrival) / (p.age < p.arrival ? p.arrival : p.life - p.arrival);
      const point = vapourPoint(glass, this.benchY, p.plan, p.lane, p.seed, u, p.sourceY);
      p.x = point.x;
      p.y = point.y;
      p.size = 5 + 3 * p.seed + Math.max(0, u) * (p.plan.cold ? 6 : 10);
    }

    for (let i = this.haze.length - 1; i >= 0; i -= 1) {
      const h = this.haze[i]!;
      h.age += dt;
      if (h.age < 0) continue;
      const [ex, ey] = this.eddy(h.x, h.y, surface, bed);
      const fit = immersedDisc(glass, h.x + ex * .8 * dt, h.y + (4 + ey * .8) * dt,
        h.size + 2.4 * dt, surface, bed);
      h.x = fit.x;
      h.y = fit.y;
      h.size = fit.radius;
      if (h.age > h.life) this.haze.splice(i, 1);
    }

    for (let i = this.grains.length - 1; i >= 0; i -= 1) {
      const g = this.grains[i]!;
      g.born += dt;
      if (g.born < 0) continue;
      if (g.dissolve > 0) g.r -= g.dissolve * dt * (0.4 + g.r);
      if (!g.rest) {
        const [ex, ey] = this.eddy(g.x, g.y, surface, bed);
        g.x += ex * dt;
        g.y += (g.sink + ey) * dt;
        g.rot += g.spin * dt;
        if (g.y + g.r >= bed) g.rest = true;
      } else if (g.dissolve === 0) g.fade -= dt * 0.55;
      // The visible bed can rise under a falling grain or drop as it
      // dissolves. A resting grain follows that contact until it fades.
      const fit = immersedDisc(glass, g.x, g.rest ? bed : g.y, g.r, surface, bed);
      g.x = fit.x;
      g.y = fit.y;
      g.r = fit.radius;
      if (g.fade <= 0 || g.r <= 0.12) this.grains.splice(i, 1);
    }

    for (let i = this.fragments.length - 1; i >= 0; i -= 1) {
      const f = this.fragments[i]!;
      f.age += dt;
      f.vy += 150 * dt;
      f.x += f.vx * dt;
      f.y += f.vy * dt;
      f.rot += f.spin * dt;
      const floor = this.benchY - f.r * 0.5;
      if (f.y > floor && f.vy > 0) {
        f.y = floor;
        if (f.drop) f.life = Math.min(f.life, f.age + 0.12);
        f.vy *= -0.28; f.vx *= 0.55; f.spin *= 0.4;
      }
      if (f.age > f.life) this.fragments.splice(i, 1);
    }
  }

  private drawPuffs(batch: SpriteBatch, interior: boolean): void {
    for (const p of this.puffs) {
      // Only the outgoing leg is clipped. Cold returning fog at the same
      // height travels on the other side of the glass.
      if ((p.age < p.arrival) !== interior) continue;
      const k = p.age / p.life;
      const bell = Math.min(1, k * 5) * (1 - k) ** .8;
      batch.push(SPRITE.vapour, p.x, p.y, p.size, p.seed * 6.28 + this.time * .1 * (p.seed - .5),
        [1, 1, 1], p.plan.opacity * (.7 + .3 * p.seed) * bell, p.seed, k);
    }
  }

  /** What is inside the glass; the caller clips this to the silhouette. */
  drawInside(batch: SpriteBatch, plan: FxPlan): void {
    this.drawPuffs(batch, true);
    for (const h of this.haze) {
      if (h.age < 0) continue;
      const k = h.age / h.life;
      batch.push(SPRITE.vapour, h.x, h.y, h.size, h.seed * 6.28, h.colour, 0.62 * Math.min(1, k * 6) * (1 - k), h.seed, k * 0.5);
    }
    for (const g of this.grains) {
      if (g.born < 0) continue;
      const nucleating = g.dissolve > 0 ? 1 : Math.min(1, g.born * 2.2);
      batch.push(SPRITE.grain, g.x, g.y, g.r * (0.35 + 0.65 * nucleating), g.rot, g.colour, Math.min(1, g.fade) * nucleating, g.seed, 0);
    }
    for (const b of this.bubbles) {
      const flat = bubbleAspect(b);
      const alpha = plan.foam ? Math.min(1, (b.y - plan.surfaceY) / (2 * b.r)) : 1;
      batch.push(SPRITE.gasBubble, b.x, b.y, b.r / Math.sqrt(flat), Math.sin(b.phase) * 0.22 * b.wobble, plan.liquidColour, alpha, b.seed, 0, flat);
    }
    for (const m of this.marks) {
      const k = m.age / 0.34;
      const size = Math.min(m.r * (.4 + .2 * k), (plan.depositY - plan.surfaceY) * .5);
      const y = Math.max(this.glass.rimY + size, plan.surfaceY - size * .5);
      const { left, right } = corridor(this.glass, y - size, y + size);
      const width = Math.min(size * (2.2 + 2 * k), (right - left) * .5);
      const x = Math.max(left + width, Math.min(right - width, m.x));
      batch.push(SPRITE.ring, x, y, size, 0, [1, 1, 1], .6 * (1 - k), 0, k, width / size);
    }
  }

  drawOutside(batch: SpriteBatch, plan: FxPlan): void {
    const { glass } = this;
    if (plan.flame) {
      const { baseY, height, halfWidth, tongues, colour, seed } = plan.flame;
      // Outer tongues first, shorter and leaning out; the tall one in front.
      for (let i = tongues - 1; i >= 0; i -= 1) {
        const side = i === 0 ? 0 : (i % 2 === 1 ? 1 : -1) * Math.ceil(i / 2) / Math.ceil((tongues - 1) / 2);
        const own = (seed + i * 0.377) % 1;
        const breathing = 1 + 0.07 * Math.sin(this.time * (5.1 + own * 3) + own * 9);
        const tall = height * (1 - 0.42 * Math.abs(side)) * breathing;
        const wide = tongues === 1 ? halfWidth : halfWidth * 0.66;
        batch.push(SPRITE.flame, 50 + side * halfWidth * 0.52, baseY - tall / 2, tall / 2, side * 0.10, colour, i === 0 ? 1 : 0.8, own, Math.abs(side), wide / (tall / 2));
      }
    }
    this.drawPuffs(batch, false);
    if (this.burstAge < 0.7) {
      batch.push(SPRITE.shock, 50, (glass.rimY + glass.floorY) / 2, 30 + 40 * this.burstMagnitude, 0, plan.liquidColour, 1, 0, this.burstAge / 0.7);
    }
    for (const f of this.fragments) {
      const alpha = Math.min(1, (f.life - f.age) * 3.5);
      if (f.drop) {
        const speed = Math.hypot(f.vx, f.vy);
        batch.push(SPRITE.droplet, f.x, f.y, f.r, Math.atan2(f.vy, f.vx), plan.liquidColour, alpha, f.seed, 0, 1 + Math.min(1.6, speed / 90));
      } else batch.push(SPRITE.shard, f.x, f.y, f.r, f.rot, [0.62, 0.78, 0.86], alpha, f.seed, f.age, f.aspect);
    }
  }
}
