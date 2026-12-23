/**
 * How a colour spreads through a liquid on its way to the colour it ends as.
 *
 * The engine gives two states: the liquid before and the liquid after. This
 * is the transport between them, and it never chooses a colour of its own.
 * One scalar is carried by a small incompressible flow: `c`, how much of the
 * change a point has seen, 0 for the old liquid and 1 for the new one. More
 * than 1 is an incoming plume that has not yet been diluted.
 *
 * `c` becomes a colour by Beer–Lambert interpolation, transmittances
 * multiplying as concentrations add. That is what a dye does, and it passes
 * exactly through both of the engine's colours. For a reaction it is only an
 * interpolation, and says no more than "from this, to this".
 *
 * Everything ends at `c = 1` everywhere, which is the engine's own picture.
 */

import { advectVelocity, enforceBoundaries, makeGrid, project, type FluidGrid } from "../fluid";
import { mulberry32 } from "../random";
import type { GlassProfile } from "./glassProfile";

type Srgb = readonly [number, number, number];

/** Fine cell for the dye, coarse cell for the flow, in drawing units. */
export const DYE_CELL = 2 / 3;
const FLOW_CELL = 2;
export const LUT_STEPS = 256;
/** Deepest an undiluted plume may read, in multiples of the final change. */
const MAX_C = 4;

const toLinear = (v: number): number => {
  const s = Math.max(0, Math.min(255, v)) / 255;
  return s <= 0.04045 ? s / 12.92 : ((s + 0.055) / 1.055) ** 2.4;
};
const toSrgb = (l: number): number => {
  const c = Math.max(0, Math.min(1, l));
  return 255 * (c <= 0.0031308 ? c * 12.92 : 1.055 * c ** (1 / 2.4) - 0.055);
};
/** Darkest transmittance a logarithm is taken of. */
const FLOOR = 0.002;

/**
 * How solidly a transmitted colour is painted. Pure water transmits white,
 * and an opaque white block would be the wrong physics on screen.
 */
export function liquidOpacity(c: Srgb): number {
  return 0.16 + 0.78 * (1 - Math.min(c[0], c[1], c[2]) / 255);
}

export interface ColourPath {
  from: Srgb;
  to: Srgb;
  /** The undiluted incoming liquid, when the engine named its colour. */
  pure?: Srgb;
  /** `c` of that undiluted liquid: total volume over incoming volume. */
  pureAt?: number;
}

/** The highest `c` a path has a colour for. */
export function pathCeiling(path: ColourPath): number {
  return path.pure && path.pureAt ? Math.max(1.2, Math.min(12, path.pureAt)) : MAX_C;
}

export function pathColour(path: ColourPath, c: number): [number, number, number] {
  const ceiling = pathCeiling(path);
  const at = Math.max(0, Math.min(ceiling, c));
  // The engine's own colours, not a round trip through a logarithm.
  if (at === 0) return [...path.from];
  if (at === 1) return [...path.to];
  return [0, 1, 2].map((k) => {
    const a = Math.log(Math.max(FLOOR, toLinear(path.from[k]!)));
    const b = Math.log(Math.max(FLOOR, toLinear(path.to[k]!)));
    if (at < 1 || !path.pure) return toSrgb(Math.exp(a + (b - a) * at));
    const p = Math.log(Math.max(FLOOR, toLinear(path.pure[k]!)));
    return toSrgb(Math.exp(b + ((p - b) * (at - 1)) / (ceiling - 1)));
  }) as [number, number, number];
}

export interface Palette { rgba: Uint8ClampedArray; ceiling: number }

/** Suspended solid on the way: how opaque and what colour, before and after. */
export interface Veil { from: number; to: number; fromColour: Srgb; toColour: Srgb }

/** The share of a full suspension that is painted, as in the still picture. */
export const VEIL = 0.85;

/** The cloud where the liquid has seen `c` of the change. */
export function veilAt(veil: Veil, c: number, ceiling = MAX_C): { alpha: number; colour: Srgb } {
  // Solid forms as soon as the two meet, so a little of the change clouds more
  // than its share. An undiluted plume is only the liquid that came in, which
  // was not cloudy yet.
  const pure = Math.max(0, (c - 1.5) / Math.max(1e-6, ceiling - 1.5));
  const share = c <= 1 ? 1 - (1 - c) ** 2 : 1 - Math.min(1, pure) ** 2;
  const alpha = VEIL * (veil.from + (veil.to - veil.from) * share);
  const old = veil.from * (1 - share);
  const fresh = veil.to * share;
  const part = old + fresh > 0 ? fresh / (old + fresh) : 1;
  return { alpha, colour: [0, 1, 2].map((k) => veil.fromColour[k]! + (veil.toColour[k]! - veil.fromColour[k]!) * part) as unknown as Srgb };
}

export function palette(path: ColourPath, veil?: Veil): Palette {
  const ceiling = pathCeiling(path);
  const rgba = new Uint8ClampedArray((LUT_STEPS + 1) * 4);
  for (let i = 0; i <= LUT_STEPS; i += 1) {
    const c = (i / LUT_STEPS) * ceiling;
    const colour = pathColour(path, c);
    const alpha = liquidOpacity(colour);
    if (!veil) { rgba.set([...colour, alpha * 255], i * 4); continue; }
    // One coat over the other, as the still picture lays them.
    const cloud = veilAt(veil, c, ceiling);
    const whole = cloud.alpha + alpha * (1 - cloud.alpha);
    const mixed = colour.map((v, k) => (cloud.colour[k]! * cloud.alpha + v * alpha * (1 - cloud.alpha)) / whole);
    rgba.set([mixed[0]!, mixed[1]!, mixed[2]!, whole * 255], i * 4);
  }
  return { rgba, ceiling };
}

/** Liquid arriving: where it enters and how far its momentum carries it. */
export interface Jet { x: number; y: number; radius: number; reach: number; speed: number }

export interface MixStep {
  surfaceY: number;
  /** Mean `c` the liquid should have reached by now. */
  target: number;
  jet?: Jet | null;
  /** Change that starts where dissolving solid lies, this many units deep. */
  fromFloor?: number;
  /** The change has no place it starts from: it happens all through. */
  everywhere?: boolean;
  /** 0-1, how hard the stirrer drives the flow. */
  stir?: number;
  /** 0-1, eddies left over from what was just poured in. */
  churn?: number;
  /** Per second, how fast every point goes home to the engine's answer. */
  settle: number;
}

export class LiquidMix {
  readonly x0: number;
  readonly y0: number;
  readonly w: number;
  readonly h: number;
  /** Share of the change each fine cell has seen. */
  readonly c: Float32Array;
  /** How far a point of a layered liquid is from its own depth, or null. */
  readonly lift: Float32Array | null;
  readonly flow: FluidGrid;
  private readonly scratch: Float32Array;
  private readonly liftScratch: Float32Array | null;
  private readonly corners: Float32Array;
  private readonly spanL: Int16Array;
  private readonly spanR: Int16Array;
  private readonly glassSolid: Uint8Array;
  private readonly cu: Float32Array;
  private readonly cv: Float32Array;
  private readonly rand: () => number;
  private top = -1;
  private time = 0;
  private readonly phase: number;

  constructor(glass: GlassProfile, seed: number, layered: boolean) {
    let left = Infinity;
    let right = -Infinity;
    for (let y = glass.rimY; y <= glass.floorY; y += 1) {
      left = Math.min(left, glass.left(y));
      right = Math.max(right, glass.right(y));
    }
    // One cell of wall each side: the picture is stretched past the glass and
    // clipped by it, so its own soft border never shows.
    this.x0 = (Math.floor(left / FLOW_CELL) - 1) * FLOW_CELL;
    this.y0 = Math.floor(glass.rimY / FLOW_CELL) * FLOW_CELL;
    const gw = Math.ceil((right - this.x0) / FLOW_CELL) + 1;
    const gh = Math.ceil((glass.floorY - this.y0) / FLOW_CELL);
    this.flow = makeGrid(gw, gh, FLOW_CELL, 0);
    this.w = Math.round((gw * FLOW_CELL) / DYE_CELL);
    this.h = Math.round((gh * FLOW_CELL) / DYE_CELL);
    this.c = new Float32Array(this.w * this.h);
    this.lift = layered ? new Float32Array(this.w * this.h) : null;
    this.scratch = new Float32Array(this.w * this.h);
    this.liftScratch = layered ? new Float32Array(this.w * this.h) : null;
    this.corners = new Float32Array((gw + 1) * (gh + 1));
    this.cu = new Float32Array(gw * gh);
    this.cv = new Float32Array(gw * gh);
    this.rand = mulberry32(seed);
    this.phase = this.rand() * 6.28;
    this.spanL = new Int16Array(this.h);
    this.spanR = new Int16Array(this.h);
    for (let y = 0; y < this.h; y += 1) {
      const at = this.y0 + (y + 0.5) * DYE_CELL;
      this.spanL[y] = Math.max(0, Math.floor((glass.left(at) - this.x0) / DYE_CELL));
      this.spanR[y] = Math.min(this.w - 1, Math.ceil((glass.right(at) - this.x0) / DYE_CELL) - 1);
    }
    this.glassSolid = new Uint8Array(gw * gh);
    for (let y = 0; y < gh; y += 1) {
      const at = this.y0 + (y + 0.5) * FLOW_CELL;
      for (let x = 0; x < gw; x += 1) {
        const px = this.x0 + (x + 0.5) * FLOW_CELL;
        this.glassSolid[y * gw + x] = px > glass.left(at) && px < glass.right(at) && at > glass.rimY && at < glass.floorY ? 0 : 1;
      }
    }
  }

  /** Start a change: everything is still the old liquid. */
  reset(value = 0): void {
    this.c.fill(value);
    this.lift?.fill(0);
    this.flow.u.fill(0);
    this.flow.v.fill(0);
    this.top = -1;
  }

  private rowOf(y: number): number {
    return Math.max(0, Math.min(this.h - 1, Math.round((y - this.y0) / DYE_CELL)));
  }

  /** The level moved: newly wet rows are the liquid that was at the surface. */
  private setSurface(surfaceY: number): void {
    const top = this.rowOf(surfaceY);
    if (top === this.top) return;
    if (this.top > top) {
      for (let y = top; y < this.top; y += 1) {
        const from = Math.min(this.h - 1, this.top) * this.w;
        this.c.copyWithin(y * this.w, from, from + this.w);
        this.lift?.copyWithin(y * this.w, from, from + this.w);
      }
    }
    this.top = top;
    const { flow, glassSolid } = this;
    const wet = Math.floor((surfaceY - this.y0) / FLOW_CELL);
    for (let i = 0; i < glassSolid.length; i += 1) {
      flow.solid[i] = glassSolid[i] || Math.floor(i / flow.w) < wet ? 1 : 0;
    }
  }

  mean(): number {
    let sum = 0;
    let cells = 0;
    for (let y = Math.max(0, this.top); y < this.h; y += 1) {
      for (let x = this.spanL[y]!; x <= this.spanR[y]!; x += 1) sum += this.c[y * this.w + x]!;
      cells += Math.max(0, this.spanR[y]! - this.spanL[y]! + 1);
    }
    return cells > 0 ? sum / cells : 1;
  }

  /** Largest distance from the settled answer anywhere in the liquid. */
  unrest(): number {
    let worst = 0;
    for (let y = Math.max(0, this.top); y < this.h; y += 1) {
      for (let x = this.spanL[y]!; x <= this.spanR[y]!; x += 1) {
        const i = y * this.w + x;
        worst = Math.max(worst, Math.abs(this.c[i]! - 1), this.lift ? Math.abs(this.lift[i]!) / 40 : 0);
      }
    }
    return worst;
  }

  private cells(): number {
    let cells = 0;
    for (let y = Math.max(0, this.top); y < this.h; y += 1) cells += Math.max(0, this.spanR[y]! - this.spanL[y]! + 1);
    return cells;
  }

  /** Add what is missing where it comes in, never past what the plume is. */
  private feed(amount: number, ceiling: number, weight: (x: number, y: number) => number, y0: number, y1: number): void {
    const from = Math.max(this.top, this.rowOf(y0));
    const to = Math.min(this.h - 1, this.rowOf(y1));
    let total = 0;
    for (let y = from; y <= to; y += 1) {
      const py = this.y0 + (y + 0.5) * DYE_CELL;
      for (let x = this.spanL[y]!; x <= this.spanR[y]!; x += 1) {
        total += weight(this.x0 + (x + 0.5) * DYE_CELL, py);
      }
    }
    if (total <= 0) return;
    for (let y = from; y <= to; y += 1) {
      const py = this.y0 + (y + 0.5) * DYE_CELL;
      for (let x = this.spanL[y]!; x <= this.spanR[y]!; x += 1) {
        const i = y * this.w + x;
        const share = weight(this.x0 + (x + 0.5) * DYE_CELL, py) / total;
        if (share > 0) this.c[i] = Math.max(this.c[i]!, Math.min(ceiling, this.c[i]! + amount * share));
      }
    }
  }

  step(dt: number, now: MixStep, ceiling: number): void {
    this.time += dt;
    this.setSurface(now.surfaceY);
    const missing = (now.target - this.mean()) * this.cells();
    const jitter = (this.rand() - 0.5) * 1.6;
    if (missing > 0 && now.jet) {
      const { x, y, radius, reach } = now.jet;
      const jx = x + jitter;
      const r2 = 2 * radius * radius;
      this.feed(missing, ceiling, (px, py) => {
        const deep = Math.max(0, py - y) / reach;
        return deep > 1 ? 0 : Math.exp(-((px - jx) ** 2) / (r2 * (0.6 + deep))) * (1 - deep * 0.7);
      }, y, y + reach);
    } else if (missing > 0 && now.fromFloor !== undefined) {
      const floor = this.y0 + this.h * DYE_CELL;
      const wave = this.time * 1.7;
      this.feed(missing, ceiling, (px, py) => {
        const up = (floor - py) / now.fromFloor!;
        return up > 1 ? 0 : (1 - up) * (0.55 + 0.45 * Math.sin(px * 0.33 + wave) * Math.sin(px * 0.13 - wave * 0.6));
      }, floor - now.fromFloor, floor);
    }
    this.drive(dt, now, jitter);
    this.carry(dt);
    const k = 1 - Math.exp(-now.settle * dt);
    const everywhere = missing > 0 && now.everywhere ? missing / Math.max(1, this.cells()) : 0;
    for (let y = this.top; y < this.h; y += 1) {
      for (let x = this.spanL[y]!; x <= this.spanR[y]!; x += 1) {
        const i = y * this.w + x;
        this.c[i] = this.c[i]! + everywhere + (now.target - this.c[i]! - everywhere) * k;
        if (this.lift) this.lift[i] = this.lift[i]! * (1 - k);
      }
    }
  }

  /** Forces, then the projection that makes the flow a liquid's. */
  private drive(dt: number, now: MixStep, jitter: number): void {
    const g = this.flow;
    const at = (x: number, y: number): number => {
      const fx = Math.min(this.w - 1, Math.floor(((x + 0.5) * FLOW_CELL) / DYE_CELL));
      const fy = Math.min(this.h - 1, Math.floor(((y + 0.5) * FLOW_CELL) / DYE_CELL));
      return this.c[fy * this.w + fx]!;
    };
    // Concentrated solution is denser than what it is poured into.
    for (let y = 1; y < g.h; y += 1) {
      for (let x = 0; x < g.w; x += 1) {
        const i = y * g.w + x;
        if (g.solid[i] || g.solid[i - g.w]) continue;
        const rich = (at(x, y - 1) + at(x, y)) / 2 - now.target;
        g.v[i] = g.v[i]! + Math.max(-1, Math.min(3, rich)) * 34 * dt;
      }
    }
    if (now.jet) {
      const { x, y, radius, reach, speed } = now.jet;
      for (let row = 1; row < g.h; row += 1) {
        const py = this.y0 + row * FLOW_CELL;
        if (py < y || py > y + reach) continue;
        for (let col = 0; col < g.w; col += 1) {
          const off = (this.x0 + (col + 0.5) * FLOW_CELL - x - jitter) / (radius + 1);
          const push = speed * Math.exp(-off * off) * (1 - (py - y) / reach);
          const i = row * g.w + col;
          if (push > g.v[i]!) g.v[i] = push;
        }
      }
    }
    if (now.stir) this.whirl(now.stir, dt, now.surfaceY);
    if (now.churn) this.eddies(now.churn, dt);
    const keep = Math.exp(-0.7 * dt);
    for (let i = 0; i < g.u.length; i += 1) g.u[i] = g.u[i]! * keep;
    for (let i = 0; i < g.v.length; i += 1) g.v[i] = g.v[i]! * keep;
    enforceBoundaries(g);
    project(g, 14);
    advectVelocity(g, dt);
  }

  /**
   * A bar turning on the floor of a round vessel: down the middle, out along
   * the floor, up the walls, with eddies carried round on top of it.
   */
  private whirl(strength: number, dt: number, surfaceY: number): void {
    const g = this.flow;
    const width = g.w * FLOW_CELL;
    const floor = this.y0 + g.h * FLOW_CELL;
    const depth = Math.max(4, floor - surfaceY);
    const speed = 26 + 84 * strength;
    const pull = 1 - Math.exp(-7 * dt);
    const spin = this.time * (2.2 + 4.5 * strength);
    const psi = (px: number, py: number): number => {
      const s = (px - this.x0) / width;
      const d = Math.max(0, Math.min(1, (py - surfaceY) / depth));
      const walls = Math.sin(Math.PI * d) * Math.sin(Math.PI * Math.max(0, Math.min(1, s)));
      return walls * (Math.sin(2 * Math.PI * s) * 0.16 * width
        + Math.sin(7 * s + spin) * Math.cos(4.2 * d - spin * 0.7) * 0.16 * width);
    };
    const scale = (speed * 0.55) / FLOW_CELL;
    this.curl((x, y) => psi(this.x0 + x * FLOW_CELL, this.y0 + y * FLOW_CELL) * scale, (old, want) => old + (want - old) * pull);
  }

  /** A drifting, divergence-free push: the small swirls a real pour leaves. */
  private eddies(strength: number, dt: number): void {
    const t = this.time;
    const psi = (x: number, y: number): number =>
      Math.sin(x * 0.17 + t * 1.3 + this.phase) * Math.cos(y * 0.21 - t * 0.9)
      + 0.62 * Math.sin(x * 0.34 - t * 2.1 + y * 0.11) * Math.sin(y * 0.31 + t * 1.6 + this.phase * 2)
      + 0.34 * Math.cos(x * 0.61 + y * 0.52 + t * 2.7) * Math.sin(y * 0.66 - x * 0.18 - t * 1.9);
    const push = (strength * 300 * dt) / FLOW_CELL;
    this.curl((x, y) => psi(x * FLOW_CELL, y * FLOW_CELL) * push, (old, more) => old + more);
  }

  /** Blend the flow of a stream function, given at the cell corners, into this one. */
  private curl(psi: (x: number, y: number) => number, blend: (old: number, flow: number) => number): void {
    const { flow: g, corners } = this;
    const wide = g.w + 1;
    const from = Math.min(g.h - 1, Math.floor((this.top * DYE_CELL) / FLOW_CELL));
    for (let y = from; y <= g.h; y += 1) for (let x = 0; x <= g.w; x += 1) corners[y * wide + x] = psi(x, y);
    for (let y = from; y < g.h; y += 1) {
      for (let x = 0; x < g.w; x += 1) {
        const at = y * wide + x;
        const vi = y * g.w + x;
        g.u[at] = blend(g.u[at]!, corners[at]! - corners[at + wide]!);
        g.v[vi] = blend(g.v[vi]!, corners[at + 1]! - corners[at]!);
      }
    }
  }

  /** The change turned out to be bigger: what was seen of it is a smaller part. */
  rescale(factor: number): void {
    for (let i = 0; i < this.c.length; i += 1) this.c[i] = this.c[i]! * factor;
  }

  /** Furthest any of a layered liquid is from its own layer, in units. */
  get stirred(): number {
    let most = 0;
    if (this.lift) for (let y = this.top; y < this.h; y += 2) {
      for (let x = this.spanL[y]!; x <= this.spanR[y]!; x += 3) most = Math.max(most, Math.abs(this.lift[y * this.w + x]!));
    }
    return most;
  }

  /** Semi-Lagrangian transport of the fine fields through the coarse flow. */
  private carry(dt: number): void {
    const g = this.flow;
    const { cu, cv, w, h } = this;
    for (let y = 0; y < g.h; y += 1) {
      for (let x = 0; x < g.w; x += 1) {
        cu[y * g.w + x] = (g.u[y * (g.w + 1) + x]! + g.u[y * (g.w + 1) + x + 1]!) / 2;
        cv[y * g.w + x] = (g.v[y * g.w + x]! + g.v[(y + 1) * g.w + x]!) / 2;
      }
    }
    // Where each point's liquid was a moment ago. Both fields come from the
    // same place, so it is worked out once.
    const ratio = DYE_CELL / FLOW_CELL;
    const back = dt / DYE_CELL;
    const { c, lift, scratch, liftScratch, spanL, spanR, top } = this;
    for (let y = top; y < h; y += 1) {
      const gy = Math.max(0, Math.min(g.h - 1.001, (y + 0.5) * ratio - 0.5));
      const up = Math.floor(gy) * g.w;
      const down = up + g.w;
      const ty = gy - Math.floor(gy);
      for (let x = spanL[y]!; x <= spanR[y]!; x += 1) {
        const gx = Math.max(0, Math.min(g.w - 1.001, (x + 0.5) * ratio - 0.5));
        const x0 = gx | 0;
        const tx = gx - x0;
        const u0 = cu[up + x0]! + (cu[down + x0]! - cu[up + x0]!) * ty;
        const u1 = cu[up + x0 + 1]! + (cu[down + x0 + 1]! - cu[up + x0 + 1]!) * ty;
        const v0 = cv[up + x0]! + (cv[down + x0]! - cv[up + x0]!) * ty;
        const v1 = cv[up + x0 + 1]! + (cv[down + x0 + 1]! - cv[up + x0 + 1]!) * ty;
        const by = Math.max(top, Math.min(h - 1.001, y - (v0 + (v1 - v0) * tx) * back));
        const row = by | 0;
        const next = row + 1;
        const bx = Math.max(spanL[row]!, Math.min(spanR[row]!, x - (u0 + (u1 - u0) * tx) * back));
        const rx = bx | 0;
        const fx = bx - rx;
        const fy = by - row;
        const a = row * w + rx;
        const b = row * w + Math.min(spanR[row]!, rx + 1);
        const d = next * w + Math.max(spanL[next]!, Math.min(spanR[next]!, rx));
        const e = next * w + Math.max(spanL[next]!, Math.min(spanR[next]!, rx + 1));
        const near = c[a]! + (c[b]! - c[a]!) * fx;
        scratch[y * w + x] = near + (c[d]! + (c[e]! - c[d]!) * fx - near) * fy;
        if (lift && liftScratch) {
          // A layer's own depth travels with it: where it came from is part
          // of how far it now is from home.
          const above = lift[a]! + (lift[b]! - lift[a]!) * fx;
          liftScratch[y * w + x] = above + (lift[d]! + (lift[e]! - lift[d]!) * fx - above) * fy + (by - y) * DYE_CELL;
        }
      }
    }
    for (let y = top; y < h; y += 1) {
      const [from, to] = [y * w + spanL[y]!, y * w + spanR[y]! + 1];
      c.set(scratch.subarray(from, to), from);
      if (lift && liftScratch) lift.set(liftScratch.subarray(from, to), from);
    }
  }

  /**
   * Write the liquid into an image `w` × `h`. `bands` are the engine's
   * layers, bottom first, each with its colours and the y of its top. Cells
   * beyond the wall or above the surface repeat their neighbour, so the
   * caller can scale the image smoothly and clip it to the real outline.
   */
  paint(out: Uint8ClampedArray, bands: readonly { top: number; colours: Palette }[]): void {
    const { w, h, c, lift } = this;
    const last = bands.length - 1;
    if (last < 0) return;
    const pixels = new Uint32Array(out.buffer, out.byteOffset, out.length >> 2);
    const luts = bands.map(({ colours }) => new Uint32Array(colours.rgba.buffer, colours.rgba.byteOffset, LUT_STEPS + 1));
    const scales = bands.map(({ colours }) => LUT_STEPS / colours.ceiling);
    for (let y = this.top; y < h; y += 1) {
      const l = this.spanL[y]!;
      const r = this.spanR[y]!;
      const py = this.y0 + (y + 0.5) * DYE_CELL;
      const at = y * w;
      for (let x = l; x <= r; x += 1) {
        const i = at + x;
        const depth = lift ? py + lift[i]! : py;
        let band = 0;
        while (band < last && depth < bands[band]!.top) band += 1;
        const step = c[i]! * scales[band]! + 0.5;
        pixels[i] = luts[band]![step < 0 ? 0 : step > LUT_STEPS ? LUT_STEPS : step | 0]!;
      }
      // The picture runs on into the walls and is cut by them.
      pixels.fill(pixels[at + l]!, at, at + l);
      pixels.fill(pixels[at + r]!, at + r + 1, at + w);
    }
    for (let y = 0; y < this.top; y += 1) pixels.copyWithin(y * w, this.top * w, (this.top + 1) * w);
  }
}
