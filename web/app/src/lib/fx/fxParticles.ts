/**
 * Everything on the stage that is not foam: gas crossing a liquid, vapour
 * leaving it, solid coming out of it, and a vessel coming apart.
 *
 * Each population is driven by a `FxPlan`, which is where the engine's
 * numbers become rates and sizes. This module only moves what the plan
 * orders. Fixed step, seeded generator: the same ledger draws the same run.
 */

import { mulberry32 } from "../random";
import type { FxPlan, GasSource, Rgb } from "./fxPlan";
import type { GlassProfile } from "./glassProfile";
import { WALL_THICKNESS } from "./glassProfile";
import { SPRITE, type SpriteBatch } from "./spriteBatch";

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
}
interface Puff { x: number; y: number; vx: number; vy: number; size: number; grow: number; age: number; life: number; seed: number; alpha: number; cold: boolean }
interface Haze { x: number; y: number; size: number; age: number; life: number; seed: number; colour: Rgb }
interface Grain { x: number; y: number; r: number; sink: number; seed: number; rot: number; spin: number; born: number; fade: number; colour: Rgb; dissolve: number; rest: boolean }
interface Fragment { x: number; y: number; vx: number; vy: number; r: number; rot: number; spin: number; seed: number; age: number; life: number; drop: boolean; aspect: number }
interface Mark { x: number; y: number; r: number; age: number }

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

  private bear(source: GasSource, plan: FxPlan): void {
    const { glass } = this;
    // Gas comes off fixed sites — scratches, grains, an electrode — so the
    // beads climb in trains instead of appearing anywhere at random.
    const site = Math.floor(this.rand() * source.sites);
    const spot = mulberry32((site + 1) * 7919 + source.kind.length * 104729);
    const wall = source.kind === "fizz" && spot() < 0.28;
    const depth = plan.floorY - plan.surfaceY;
    let y = plan.floorY - 0.6 - (wall ? spot() * depth * 0.8 : 0);
    const l = glass.left(y) + 0.8;
    const r = glass.right(y) - 0.8;
    let x = wall ? (spot() < 0.5 ? l : r) : l + spot() * (r - l);
    if (source.at) {
      x = source.at + (spot() - 0.5) * 3.4;
      y = plan.surfaceY + depth * (0.25 + 0.65 * spot());
    }
    const rest = source.radius * (0.55 + 0.9 * this.rand() ** 1.6);
    this.bubbles.push({
      x, y, r: 0.12, rest, seed: this.rand(), phase: this.rand() * 6.28, wobble: 0,
      held: source.kind === "boil" ? this.between(0.03, 0.12) : this.between(0.08, 0.38),
      dome: -1,
    });
  }

  private emit(plan: FxPlan, dt: number): void {
    if (plan.surfaceY < plan.floorY - 2) {
      for (const source of plan.gas) {
        let owed = (this.owed.get(source.kind + source.at) ?? 0) + source.perSecond * dt;
        while (owed >= 1) {
          owed -= 1;
          if (this.bubbles.length < MAX_GAS_BUBBLES) this.bear(source, plan);
        }
        this.owed.set(source.kind + source.at, owed);
      }
    }
    const vapour = plan.vapour;
    if (vapour) {
      this.vapourOwed += vapour.perSecond * dt;
      while (this.vapourOwed >= 1) {
        this.vapourOwed -= 1;
        if (this.puffs.length >= MAX_PUFFS) continue;
        const y = Math.min(plan.surfaceY, plan.floorY - 2) - 1;
        const l = this.glass.left(y);
        const r = this.glass.right(y);
        const life = vapour.cold ? this.between(2.6, 4) : this.between(1.7, 2.7);
        const rise = Math.max(8, y - this.glass.rimY + vapour.reach) / (life * 0.8);
        this.puffs.push({
          x: this.between(l + (r - l) * 0.18, r - (r - l) * 0.18), y,
          vx: this.between(-1, 1), vy: -rise * this.between(0.8, 1.15),
          size: this.between(5, 8.5), grow: vapour.cold ? this.between(2, 3.6) : this.between(3.4, 6),
          age: 0, life, seed: this.rand(), alpha: vapour.opacity * this.between(0.7, 1), cold: vapour.cold,
        });
      }
    }
    for (const fall of plan.grains) {
      if (this.seenGrains.has(fall.at)) continue;
      this.seenGrains.add(fall.at);
      this.stirred = 1;
      const depth = plan.floorY - plan.surfaceY;
      if (depth < 3) continue;
      if (!fall.dissolving) {
        // New solid is finest where it forms: a milky front that thins as
        // the grains grow out of it and fall.
        const clouds = Math.round(6 + fall.count / 40);
        for (let i = 0; i < clouds; i += 1) {
          const y = plan.surfaceY + depth * (0.05 + 0.75 * this.rand());
          this.haze.push({
            x: this.between(this.glass.left(y) + 4, this.glass.right(y) - 4), y,
            size: this.between(8, 15), age: -this.rand() * 0.5, life: this.between(2.2, 3.8), seed: this.rand(), colour: fall.colour,
          });
        }
      }
      const count = Math.min(fall.count, MAX_GRAINS - this.grains.length);
      for (let i = 0; i < count; i += 1) {
        const y = fall.dissolving
          ? plan.surfaceY + depth * 0.08 * this.rand()
          : plan.surfaceY + depth * (0.04 + 0.72 * this.rand() ** 1.4);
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
  private eddy(x: number, y: number, plan: FxPlan): [number, number] {
    const depth = Math.max(4, plan.floorY - plan.surfaceY);
    const u = ((x - 50) / 30) * Math.PI;
    const v = ((y - plan.surfaceY) / depth) * Math.PI;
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
    this.emit(plan, dt);
    const { glass } = this;

    for (let i = this.bubbles.length - 1; i >= 0; i -= 1) {
      const b = this.bubbles[i]!;
      if (b.dome >= 0) {
        b.dome -= dt;
        b.y = plan.surfaceY - b.r * 0.25;
        if (b.dome < 0 || plan.foam) {
          this.surfaced += 1;
          if (!plan.foam && b.r > 0.5) this.marks.push({ x: b.x, y: plan.surfaceY - b.r * 0.3, r: b.r, age: 0 });
          this.bubbles.splice(i, 1);
        }
        continue;
      }
      if (b.held > 0) {
        b.held -= dt;
        b.r += (b.rest * 0.6 - b.r) * (1 - Math.exp(-dt * 9));
        continue;
      }
      b.r += (b.rest - b.r) * (1 - Math.exp(-dt * 2.4));
      // Rise speed goes with the square root of size; a large bubble is
      // flattened by its own drag and zigzags, a small one climbs straight.
      const rise = 9 + 27 * Math.sqrt(b.r);
      b.phase += dt * (7 + 5 / (0.4 + b.r));
      b.wobble = Math.min(1, b.r / 2.2);
      b.y -= rise * dt;
      b.x += Math.cos(b.phase) * (2 + 7 * b.wobble) * dt;
      const l = glass.left(b.y) + b.r;
      const r = glass.right(b.y) - b.r;
      if (l < r) b.x = Math.max(l, Math.min(r, b.x));
      if (b.y - b.r * 0.4 <= plan.surfaceY) {
        b.y = plan.surfaceY;
        b.dome = this.between(0.05, 0.16 + 0.5 / (1 + b.r));
      } else if (b.y > plan.floorY) this.bubbles.splice(i, 1);
    }

    for (let i = this.marks.length - 1; i >= 0; i -= 1) {
      const m = this.marks[i]!;
      m.age += dt;
      if (m.age > 0.34) this.marks.splice(i, 1);
    }

    for (let i = this.puffs.length - 1; i >= 0; i -= 1) {
      const p = this.puffs[i]!;
      p.age += dt;
      p.size += p.grow * dt;
      const drift = Math.sin(this.time * 1.1 + p.seed * 9 + p.y * 0.05) * 5;
      p.vx += (drift - p.vx) * dt * 1.2;
      if (p.cold && p.y < glass.rimY + 1) {
        // Cold fog is heavier than air: once over the rim it pours down.
        const side = p.x < 50 ? -1 : 1;
        p.vx += side * 26 * dt;
        p.vy += 30 * dt;
      } else if (p.cold && p.y > glass.rimY && (p.x < glass.left(p.y) || p.x > glass.right(p.y))) {
        p.vy = Math.min(20, p.vy + 26 * dt);
      }
      p.x += p.vx * dt;
      p.y += p.vy * dt;
      if (p.y > glass.rimY && p.y < glass.floorY) {
        const l = glass.left(p.y);
        const r = glass.right(p.y);
        if (p.x > l - 2 && p.x < r + 2 && !(p.cold && p.vy > 0)) p.x = Math.max(l + 4, Math.min(r - 4, p.x));
        else if (p.x < 50) p.x = Math.min(p.x, l - WALL_THICKNESS - 1);
        else p.x = Math.max(p.x, r + WALL_THICKNESS + 1);
      }
      if (p.y > this.benchY - 2) { p.y = this.benchY - 2; p.vx += (p.x < 50 ? -10 : 10) * dt; p.vy = 0; }
      if (p.age > p.life) this.puffs.splice(i, 1);
    }

    for (let i = this.haze.length - 1; i >= 0; i -= 1) {
      const h = this.haze[i]!;
      h.age += dt;
      if (h.age < 0) continue;
      const [ex, ey] = this.eddy(h.x, h.y, plan);
      h.x += ex * 0.8 * dt;
      h.y = Math.min(plan.depositY, h.y + (4 + ey * 0.8) * dt);
      h.size += 2.4 * dt;
      // A puff is soft and wide, and none of it hangs over the surface.
      h.y = Math.min(plan.depositY, Math.max(h.y, plan.surfaceY + h.size * 0.62));
      if (h.age > h.life) this.haze.splice(i, 1);
    }

    for (let i = this.grains.length - 1; i >= 0; i -= 1) {
      const g = this.grains[i]!;
      g.born += dt;
      if (g.born < 0) continue;
      if (g.dissolve > 0) g.r -= g.dissolve * dt * (0.4 + g.r);
      if (!g.rest) {
        const [ex, ey] = this.eddy(g.x, g.y, plan);
        g.x += ex * dt;
        g.y += (g.sink + ey) * dt;
        g.rot += g.spin * dt;
        const l = glass.left(g.y) + g.r;
        const r = glass.right(g.y) - g.r;
        g.x = Math.max(l, Math.min(r, g.x));
        if (g.y < plan.surfaceY + g.r) g.y = plan.surfaceY + g.r;
        const bed = plan.depositY - g.r * 0.6;
        if (g.y >= bed) { g.y = bed; g.rest = true; }
      } else if (g.dissolve === 0) g.fade -= dt * 0.55;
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

  /** What is inside the glass; the caller clips this to the silhouette. */
  drawInside(batch: SpriteBatch, plan: FxPlan): void {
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
      const flat = b.dome >= 0 ? 1.1 : 1 + 0.34 * b.wobble + 0.08 * b.wobble * Math.sin(b.phase * 2.1);
      batch.push(SPRITE.gasBubble, b.x, b.y, b.r / Math.sqrt(flat), Math.sin(b.phase) * 0.22 * b.wobble, plan.liquidColour, 1, b.seed, 0, flat);
    }
    for (const m of this.marks) {
      const k = m.age / 0.34;
      batch.push(SPRITE.ring, m.x, m.y, m.r * (0.4 + 0.2 * k), 0, [1, 1, 1], 0.6 * (1 - k), 0, k, 2.2 + 2 * k);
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
    for (const p of this.puffs) {
      const k = p.age / p.life;
      const bell = Math.min(1, k * 5) * (1 - k) ** 0.8;
      batch.push(SPRITE.vapour, p.x, p.y, p.size, p.seed * 6.28 + this.time * 0.1 * (p.seed - 0.5), [1, 1, 1], p.alpha * bell, p.seed, k);
    }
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
