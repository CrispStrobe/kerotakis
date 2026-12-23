/**
 * One vessel's liquid between two of the engine's states.
 *
 * It knows no canvas. Given the clock it answers what the liquid looks like:
 * how much is there, how the glass is tilted, how far the new colour has
 * spread, what the surface is doing. It begins at the state the engine had
 * and stops at the state the engine has, and when it has stopped the still
 * picture takes over again.
 */

import type { Glassware } from "../glassware";
import { mulberry32 } from "../random";
import { profileFor, type GlassProfile } from "./glassProfile";
import { liquidOpacity, LiquidMix, palette, pathColour, veilAt, VEIL, type Veil, type ColourPath, type Jet, type Palette } from "./liquidMix";
import { cameFrom, sameLiquid, type LiquidState, type Srgb } from "./liquidState";
import { shownHeight } from "./liquidShape";
import { CARRY_MS, carried, drift, fallMs, landed, poured, resting, smooth, tilt, type PourPlan } from "./pourMotion";
import { SurfaceWaves } from "./surfaceWaves";

/** One pour, shared by the vessel it leaves, the stream and the one it enters. */
export interface PourRun {
  id: string;
  /** The effect it came from, on the `Date.now()` clock. */
  at: number;
  source: number;
  target: number;
  /** On the `performance.now()` clock. */
  start: number;
  plan: PourPlan;
  /** The source liquid's own colour, before the pour. */
  colour: Srgb;
  before: { source: LiquidState; target: LiquidState };
  /** Where the lip is held, in the target's drawing; the stage measures it. */
  lipAt: { x: number; y: number };
  /** How far the source is carried, in its own drawing's units. */
  travel: number;
  /** The level it falls to, kept current by the vessel it enters. */
  surfaceY: number;
}

/** Shared by the layers of one vessel: the surface as drawn, null at rest. */
export interface Waterline { y: number | null }

export interface Addition {
  /** Which addition this is, so that it falls in once. */
  at: number;
  phase: "liquid" | "solid" | "none";
  colour: Srgb | null;
  /** 0-1, for how much solid is seen falling. */
  magnitude: number;
}

export interface StirOrder {
  at: number;
  start: number;
  durationMs: number;
  rpm: number;
  barLengthM: number;
  tipSpeedMS: number;
  magnitude: number;
}

type Cause =
  | { kind: "pour"; runs: PourRun[] }
  | { kind: "add"; runMs: number; drops: number; width: number }
  | { kind: "floor" }
  | { kind: "through" };

interface Change { from: LiquidState; start: number; cause: Cause; endedAt: number | null }

export interface Drop { x: number; y: number; vx: number; vy: number; r: number }
export interface Grain { x: number; y: number; vx: number; vy: number; r: number; wet: boolean; fade: number; turn: number }

export interface Vortex { depth: number; radius: number; turn: number; strength: number }

export interface LiquidPicture {
  /** Upright height of the liquid; the tilted shape has the same area. */
  height: number;
  surfaceY: number;
  /** Radians the glass is turned, and the liquid's lag behind level. */
  tilt: number;
  lag: number;
  cloudiness: number;
  cloud: Srgb;
  /** Bottom first; `share` of the height, colour once mixed. */
  layers: { share: number; colour: Srgb; opacity: number }[];
  /** Painted when the colour is still spreading. */
  mix: LiquidMix | null;
  palettes: Palette[];
  waves: SurfaceWaves;
  vortex: Vortex | null;
  bar: { half: number; turn: number; sweep: number } | null;
  falling: { x: number; top: number; width: number; colour: Srgb; from: number; to: number } | null;
  drops: Drop[];
  dropColour: Srgb;
  grains: Grain[];
  grainColour: Srgb;
  /** The liquid is on its way and has not arrived. */
  awaiting: boolean;
  /** The pours into this vessel whose stream has reached it. */
  landed: string[];
  /** The glass is off the bench. */
  aloft: boolean;
}

/** One drawing unit is about a millimetre of a 400 mL beaker. */
const UNITS_PER_M = 1000;
const STEP = 1 / 60;
const ADD_TOP = -30;
/** After everything has landed, how long the last streaks may take. */
const SETTLE_MS = 1700;
const STIR_RISE = 450;
const STIR_FALL = 700;

export class LiquidMotion {
  private readonly glass: GlassProfile;
  private readonly waves = new SurfaceWaves();
  private readonly rand: () => number;
  /** Where the picture is heading: the engine's state, or, while this glass
   *  still waits to be poured from, the state it will be lifted with. */
  private now: LiquidState;
  private engine: LiquidState;
  private outs: PourRun[] = [];
  private change: Change | null = null;
  private out: PourRun | null = null;
  private inbound: PourRun[] = [];
  private stirring: StirOrder | null = null;
  private mix: LiquidMix | null = null;
  private palettes: Palette[] = [];
  private last = 0;
  private debt = 0;
  private owed = 0;
  /** On a slow screen the dye moves on every other frame, twice as far. */
  economy = false;
  private lag = 0;
  private lagSpeed = 0;
  private spin = 0;
  private wasAloft = false;
  private readonly drops: Drop[] = [];
  private readonly grains: Grain[] = [];
  private grainsDue = 0;
  private grainsFrom = 0;
  private readonly ran = new Set<string>();
  private grainColour: Srgb = [240, 243, 246];

  constructor(private readonly geometry: Glassware, private readonly seed: number, state: LiquidState) {
    this.glass = profileFor(geometry);
    this.rand = mulberry32(seed * 7919 + 13);
    this.now = state;
    this.engine = state;
  }

  /** The engine's state changed. `additions` are what was just put in. */
  setState(next: LiquidState, at: number, additions: readonly Addition[], dissolving: boolean): void {
    const solid = additions.find((addition) => addition.phase === "solid");
    if (solid && solid.at !== this.grainsFrom) {
      this.grainsFrom = solid.at;
      this.grainsDue = Math.round(26 + 110 * solid.magnitude);
      if (solid.colour) this.grainColour = solid.colour;
    }
    this.engine = next;
    if (this.outs.length > 0) return;
    const before = this.now;
    this.now = next;
    if (sameLiquid(before, next)) return;
    if (this.change?.cause.kind === "pour" && this.change.endedAt === null) { this.recolour(); return; }
    // The vessel being poured out of keeps to the pour's own schedule.
    if (this.out && next.volumeL < before.volumeL) return;
    const gained = next.volumeL - before.volumeL;
    const wet = additions.some((addition) => addition.phase === "liquid");
    let cause: Cause = { kind: "through" };
    if (wet && gained > 0) {
      const share = Math.min(1, gained / this.geometry.fullAtL);
      const drops = gained < 0.0025 ? Math.max(1, Math.min(6, Math.round(gained / 0.0004))) : 0;
      cause = {
        kind: "add",
        drops,
        runMs: drops ? 110 * drops : 380 + 900 * Math.sqrt(share),
        width: Math.min(9, 1.5 + 15 * Math.sqrt(gained)),
      };
    } else if ((dissolving || solid) && before.volumeL > 0) cause = { kind: "floor" };
    this.begin(before, at, cause);
  }

  /** Pours into this vessel; one it has already taken is not taken again. */
  pourIn(runs: readonly PourRun[]): void {
    const fresh = runs.filter((run) => !this.ran.has(`in ${run.id}`));
    if (fresh.length === 0) return;
    for (const run of fresh) this.ran.add(`in ${run.id}`);
    this.inbound = [...runs];
    const { change } = this;
    if (change?.cause.kind === "pour" && change.endedAt === null) {
      // Another stream joins one that is still running: what has arrived is a
      // smaller share of what is now on its way, and nothing drawn moves.
      const before = this.arrived(this.last || fresh[0]!.start);
      change.cause.runs.push(...fresh);
      const after = this.arrived(this.last || fresh[0]!.start);
      if (before > 0) this.mix?.rescale(after / before);
      this.recolour();
      return;
    }
    this.begin(fresh[0]!.before.target, fresh[0]!.start, { kind: "pour", runs: fresh });
  }

  /** Pours out of this vessel, one after the other. */
  pourOut(runs: readonly PourRun[]): void {
    for (const run of runs) {
      if (this.ran.has(`out ${run.id}`)) continue;
      this.ran.add(`out ${run.id}`);
      this.outs.push(run);
    }
    this.now = this.outs[0]?.before.source ?? this.now;
  }

  /** Put the glass down, and take it up again if there is more to pour. */
  private takeTurn(at: number): void {
    if (this.out && resting(this.out.plan, at - this.out.start)) {
      const { plan, before } = this.out;
      this.out = null;
      const left = plan.beforeL - plan.movedL;
      const share = left / Math.max(1e-12, before.source.volumeL);
      const rest: LiquidState = {
        ...before.source, volumeL: left,
        layers: before.source.layers.map((layer) => ({ ...layer, volumeL: layer.volumeL * share })),
      };
      // Something else happened to it meanwhile: go there from here.
      if (!this.change && left > 1e-6 && !sameLiquid(rest, this.now)) this.begin(rest, at, { kind: "through" });
    }
    if (!this.out && this.outs.length > 0 && at >= this.outs[0]!.start) {
      this.out = this.outs.shift()!;
      this.now = this.outs[0]?.before.source ?? this.engine;
      this.change = null;
      this.mix = null;
    }
  }

  stir(order: StirOrder): void {
    if (this.stirring?.at === order.at) return;
    this.stirring = order;
    if (this.now.layers.length > 1) this.ensureMix(1);
  }

  private begin(from: LiquidState, start: number, cause: Cause): void {
    this.change = { from, start, cause, endedAt: null };
    this.mix = null;
    this.recolour();
  }

  private ensureMix(value: number): void {
    if (this.mix) return;
    this.mix = new LiquidMix(this.glass, this.seed, this.now.layers.length > 1);
    this.mix.reset(value);
    if (this.palettes.length !== this.now.layers.length) {
      const veil = this.veil();
      this.palettes = this.now.layers.map((layer) => palette({ from: layer.srgb, to: layer.srgb }, veil));
    }
  }

  private path(index: number): ColourPath {
    const to = this.now.layers[index]!;
    const from = this.change ? cameFrom(to, index, this.now, this.change.from)?.srgb ?? to.srgb : to.srgb;
    const cause = this.change?.cause;
    if (cause?.kind === "pour" && cause.runs.length === 1) {
      const run = cause.runs[0]!;
      return { from, to: to.srgb, pure: run.colour, pureAt: this.now.volumeL / Math.max(1e-9, run.plan.movedL) };
    }
    return { from, to: to.srgb };
  }

  private veil(): Veil {
    const from = this.change?.from ?? this.now;
    const seen = from.cloudiness > 0.01 ? from.cloud : this.now.cloud;
    return { from: from.cloudiness, to: this.now.cloudiness, fromColour: seen, toColour: this.now.cloudiness > 0.01 ? this.now.cloud : seen };
  }

  private recolour(): void {
    const paths = this.now.layers.map((_, index) => this.path(index));
    const veil = this.veil();
    this.palettes = paths.map((path) => palette(path, veil));
    const moves = Math.abs(veil.to - veil.from) > 0.04 || paths.some((p) => p.from.some((v, k) => Math.abs(v - p.to[k]!) >= 3));
    if (moves && this.change && this.change.from.volumeL > 0) this.ensureMix(0);
  }

  /** 0-1: how much of the change has arrived. */
  private arrived(at: number): number {
    const { change } = this;
    if (!change) return 1;
    const t = at - change.start;
    const { cause } = change;
    switch (cause.kind) {
      case "pour": {
        let moved = 0;
        let share = 0;
        for (const run of cause.runs) {
          moved += run.plan.movedL;
          share += run.plan.movedL * landed(run.plan, at - run.start, run.surfaceY - run.lipAt.y);
        }
        return moved > 0 ? share / moved : 1;
      }
      case "add": {
        const since = t - this.addFall();
        if (cause.drops) return Math.max(0, Math.min(1, Math.ceil((since / cause.runMs) * cause.drops) / cause.drops));
        return smooth(since / cause.runMs) * 0.5 + Math.max(0, Math.min(1, since / cause.runMs)) * 0.5;
      }
      case "floor": return smooth((t - 260) / 1500);
      case "through": return smooth(t / 850);
    }
  }

  private addFall(): number { return fallMs(this.level() - ADD_TOP) ; }

  private level(): number {
    const from = this.change?.from ?? this.now;
    return this.geometry.by - shownHeight(this.geometry, from.volumeL, this.now.volumeL, 0);
  }

  /** What there is to draw at `at`, or null when the still picture is right. */
  frame(at: number): LiquidPicture | null {
    this.takeTurn(at);
    const { geometry, glass, out } = this;
    const share = this.arrived(at);
    const from = this.change?.from ?? this.now;
    let volume = { from: from.volumeL, to: this.now.volumeL, share };
    let turned = 0;
    let aloft = false;
    if (out) {
      const ms = at - out.start;
      if (ms >= 0 && !resting(out.plan, ms)) {
        volume = { from: out.plan.beforeL, to: out.plan.beforeL - out.plan.movedL, share: poured(out.plan, ms) };
        turned = tilt(out.plan, ms);
        aloft = true;
      } else if (ms < 0) volume = { from: out.plan.beforeL, to: out.plan.beforeL, share: 0 };
    }
    const height = shownHeight(geometry, volume.from, volume.to, volume.share);
    const surfaceY = geometry.by - height;
    for (const run of this.inbound) run.surfaceY = Math.min(surfaceY, geometry.by - 1);

    const gap = this.last === 0 ? STEP * 1000 : Math.max(0, at - this.last);
    this.last = at;
    this.debt = Math.min(0.05, this.debt + gap / 1000);
    const jets = this.landing(at, surfaceY);
    const stir = this.stirLevel(at);
    let ran = 0;
    while (this.debt >= STEP) {
      this.debt -= STEP;
      ran += STEP;
      this.tick(at, surfaceY, height, jets, stir, aloft);
    }
    // The flow is stable at any step, so a late frame takes one long one.
    this.owed = Math.min(1 / 30, this.owed + ran);
    if (this.owed > (this.economy ? 1.5 * STEP : 0)) {
      this.spread(this.owed, at, surfaceY, share, jets, stir);
      this.owed = 0;
    }
    if (this.wasAloft && !aloft) {
      // Set down: what was still swinging runs out as a wave.
      const half = (glass.right(surfaceY) - glass.left(surfaceY)) / 2;
      this.waves.lean(Math.max(-3, Math.min(3, Math.tan(this.lag) * half)) || 1.2 * (out?.plan.side ?? 1));
      this.lag = 0;
      this.lagSpeed = 0;
    }
    this.wasAloft = aloft;

    if (this.change && share >= 1) this.change.endedAt ??= at;
    const mixed = !this.mix || (this.change ? this.change.endedAt !== null && (this.mix.unrest() < 0.02 || at - this.change.endedAt > SETTLE_MS + 900) : stir <= 0 && this.mix.unrest() < 0.02);
    if (mixed) this.mix = null;
    if (this.change?.endedAt != null && !this.mix) this.change = null;
    if (this.stirring && at > this.stirring.start + this.stirring.durationMs + STIR_FALL) this.stirring = null;
    const busy = this.change || this.out || this.outs.length || this.stirring || this.mix || this.drops.length || this.grains.length
      || this.grainsDue > 0 || this.waves.height > 0.12;
    if (!busy) { this.waves.still(); this.last = 0; this.debt = 0; return null; }

    const awaiting = Boolean(this.change?.cause.kind === "pour" && share <= 0);
    const cause = this.change?.cause;
    const veil = out ? { alpha: VEIL * out.before.source.cloudiness, colour: out.before.source.cloud } : veilAt(this.veil(), share);
    return {
      height,
      surfaceY,
      tilt: turned,
      lag: this.lag,
      cloudiness: veil.alpha / VEIL,
      cloud: veil.colour,
      layers: this.layersAt(share, aloft || out !== null),
      mix: this.mix,
      palettes: this.palettes,
      waves: this.waves,
      vortex: this.vortex(stir, height, surfaceY),
      bar: this.bar(stir),
      falling: cause?.kind === "add" ? this.falling(cause, at) : null,
      drops: this.drops,
      dropColour: this.incomingColour(),
      grains: this.grains,
      grainColour: this.grainColour,
      awaiting,
      landed: this.inbound.filter((run) => landed(run.plan, at - run.start, run.surfaceY - run.lipAt.y) > 0).map((run) => run.id),
      aloft,
    };
  }

  private layersAt(share: number, pouring: boolean): LiquidPicture["layers"] {
    const { change } = this;
    const still = pouring && this.out ? this.out.before.source : null;
    const list = still ?? this.now;
    const from = change?.from;
    // Nothing of the new liquid has landed: what is seen is the old one.
    const shown = from && share <= 0 ? from : list;
    const raw = shown.layers.map((layer, index) => {
      const old = !still && from && shown !== from ? cameFrom(layer, index, this.now, from) : undefined;
      const start = still || !from || shown === from ? layer.volumeL : old?.volumeL ?? (from.volumeL > 0 ? 0 : layer.volumeL);
      const colour = change && !still && shown !== from && old ? pathColour({ from: old.srgb, to: layer.srgb }, share) : layer.srgb;
      return { volume: start + (layer.volumeL - start) * share, colour };
    });
    const total = raw.reduce((sum, layer) => sum + layer.volume, 0) || 1;
    return raw.map((layer) => ({ share: layer.volume / total, colour: layer.colour, opacity: liquidOpacity(layer.colour) }));
  }

  private incomingColour(): Srgb {
    const cause = this.change?.cause;
    if (cause?.kind === "pour") return cause.runs[cause.runs.length - 1]!.colour;
    const top = this.now.layers.length - 1;
    if (top < 0) return [226, 238, 245];
    const path = this.path(top);
    return this.change && this.change.from.volumeL > 0 ? pathColour(path, 2.4) : path.to;
  }

  private falling(cause: Extract<Cause, { kind: "add" }>, at: number): LiquidPicture["falling"] {
    if (cause.drops || !this.change) return null;
    const t = at - this.change.start;
    const fall = this.addFall();
    const head = Math.min(1, t / fall);
    const tail = Math.max(0, (t - cause.runMs) / fall);
    if (t <= 0 || tail >= 1) return null;
    return { x: 50, top: ADD_TOP, width: cause.width, colour: this.incomingColour(), from: tail, to: head };
  }

  /** Streams that are meeting the surface right now. */
  private landing(at: number, surfaceY: number): Jet[] {
    const { change } = this;
    if (!change || surfaceY >= this.geometry.by) return [];
    const deep = Math.max(3, this.geometry.by - surfaceY);
    const jet = (x: number, width: number): Jet => ({
      x: Math.max(this.glass.left(surfaceY) + 1, Math.min(this.glass.right(surfaceY) - 1, x)),
      y: surfaceY,
      radius: 0.9 + width * 0.26,
      reach: Math.min(deep, 16 + width * 3.4),
      speed: 74 + width * 6,
    });
    const { cause } = change;
    if (cause.kind === "pour") {
      return cause.runs.flatMap((run) => {
        const drop = run.surfaceY - run.lipAt.y;
        const share = landed(run.plan, at - run.start, drop);
        return share > 0 && share < 1 ? [jet(run.lipAt.x + run.plan.side * drift(drop), run.plan.width)] : [];
      });
    }
    if (cause.kind !== "add") return [];
    const since = at - change.start - this.addFall();
    return since > 0 && since < cause.runMs + (cause.drops ? 240 : 0) ? [jet(50, cause.drops ? 2 : cause.width)] : [];
  }

  private stirLevel(at: number): number {
    if (!this.stirring) return 0;
    const t = at - this.stirring.start;
    return smooth(t / STIR_RISE) * (1 - smooth((t - this.stirring.durationMs) / STIR_FALL));
  }

  private tick(at: number, surfaceY: number, height: number, jets: Jet[], stir: number, aloft: boolean): void {
    const { glass, out, rand } = this;
    const left = glass.left(surfaceY);
    const width = Math.max(4, glass.right(surfaceY) - left);
    if (this.stirring) this.spin += ((2 * Math.PI * this.stirring.rpm) / 60) * STEP * Math.max(0.12, stir);
    if (out && aloft) {
      // Liquid in a glass that is being carried hangs back, then swings.
      const ms = at - out.start;
      const h = 16;
      const pull = (carried(out.plan, ms + h) - 2 * carried(out.plan, ms) + carried(out.plan, ms - h)) / (h * h * 1e-6);
      const want = Math.max(-0.16, Math.min(0.16, (-pull * out.travel) / 9000));
      this.lagSpeed += ((want - this.lag) * 130 - this.lagSpeed * 7) * STEP;
      this.lag += this.lagSpeed * STEP;
    }
    for (const jet of jets) {
      this.waves.poke((jet.x - left) / width, (9 + rand() * 24) * Math.min(2, jet.radius / 1.7), Math.max(0.045, (jet.radius * 1.2) / width));
      if (rand() < 0.16 * Math.min(2, jet.radius)) {
        this.drops.push({
          x: jet.x + (rand() - 0.5) * 3, y: surfaceY - 0.6,
          vx: (rand() - 0.5) * 62, vy: -(38 + rand() * 62), r: 0.45 + rand() * 0.55,
        });
      }
    }
    const cause = this.change?.cause;
    if (cause?.kind === "add" && cause.drops && this.change) {
      const t = at - this.change.start;
      const due = Math.min(cause.drops, Math.floor(t / (cause.runMs / cause.drops)) + 1);
      while (this.dropped < due && t < cause.runMs + 40) {
        this.dropped += 1;
        this.drops.push({ x: 50 + (rand() - 0.5) * 2, y: ADD_TOP, vx: 0, vy: 46, r: 2 });
      }
    } else this.dropped = 0;
    this.waves.step(STEP, width, Math.max(0.6, Math.min(5, height * 0.3)));
    this.fallDrops(surfaceY, left, width);
    this.fallGrains(surfaceY);
  }

  private spread(dt: number, at: number, surfaceY: number, share: number, jets: Jet[], stir: number): void {
    if (!this.mix) return;
    const cause = this.change?.cause;
    const { rand, geometry } = this;
    const ended = this.change?.endedAt;
    const late = ended == null ? 0 : Math.max(0, (at - ended) / SETTLE_MS);
    const settle = this.change ? (ended == null ? 0 : 0.2 + 4.5 * late * late * late + stir * 0.8) : 1.2;
    this.mix.step(dt, {
      surfaceY,
      target: this.change ? share : 1,
      jet: jets[Math.floor(rand() * jets.length)] ?? null,
      ...(cause?.kind === "floor" ? { fromFloor: Math.min(12, Math.max(4, geometry.by - surfaceY) * 0.35) } : {}),
      everywhere: cause?.kind === "through",
      stir: this.stirring ? stir * (0.35 + 0.65 * this.stirring.magnitude) : 0,
      churn: this.change ? (jets.length ? 0.9 : 0.75 * (1 - Math.min(1, late))) : 0,
      settle,
    }, Math.max(...this.palettes.map((p) => p.ceiling), 1));
  }
  private dropped = 0;

  private fallDrops(surfaceY: number, left: number, width: number): void {
    for (let i = this.drops.length - 1; i >= 0; i -= 1) {
      const drop = this.drops[i]!;
      drop.vy += (drop.r > 1.5 ? 1500 : 420) * STEP;
      drop.x += drop.vx * STEP;
      drop.y += drop.vy * STEP;
      const wall = drop.x < this.glass.left(drop.y) + drop.r || drop.x > this.glass.right(drop.y) - drop.r;
      if (wall && drop.y > this.glass.rimY) drop.vx = 0;
      drop.x = Math.max(this.glass.left(drop.y) + drop.r, Math.min(this.glass.right(drop.y) - drop.r, drop.x));
      if (drop.y >= surfaceY && drop.vy > 0) {
        this.waves.poke((drop.x - left) / width, drop.r > 1.5 ? 260 : 24, 0.07);
        this.drops.splice(i, 1);
      }
    }
  }

  private fallGrains(surfaceY: number): void {
    const { rand } = this;
    const mouth = (this.glass.rimRight - this.glass.rimLeft) * 0.2;
    for (let n = Math.min(this.grainsDue, 3); n > 0; n -= 1) {
      this.grainsDue -= 1;
      this.grains.push({ x: 50 + (rand() - 0.5) * mouth, y: ADD_TOP + rand() * 6, vx: (rand() - 0.5) * 16, vy: 40 + rand() * 30, r: 0.55 + rand() * 0.55, wet: false, fade: 1, turn: rand() * 3 });
    }
    const floor = this.geometry.by - 0.8;
    for (let i = this.grains.length - 1; i >= 0; i -= 1) {
      const grain = this.grains[i]!;
      if (!grain.wet) {
        grain.vy += 900 * STEP;
        if (grain.y > surfaceY) { grain.wet = true; grain.vx *= 0.5; }
      } else {
        // Sinking: quickly slowed, then steady with a flutter.
        grain.vy += (34 + 26 * grain.r - grain.vy) * Math.min(1, 14 * STEP);
        grain.vx += (rand() - 0.5) * 14 - grain.vx * 2 * STEP;
      }
      grain.x += grain.vx * STEP;
      grain.y += grain.vy * STEP;
      grain.turn += grain.vx * 0.02;
      grain.x = Math.max(this.glass.left(grain.y) + 1, Math.min(this.glass.right(grain.y) - 1, grain.x));
      if (grain.y >= floor) { grain.y = floor; grain.vy = 0; grain.vx = 0; grain.fade -= STEP * 1.8; }
      if (grain.fade <= 0) this.grains.splice(i, 1);
    }
  }

  /**
   * The hollow a stirred surface forms: v²/2g below its edge, with v the bar
   * tip speed the engine computed, so a gentle turn leaves it flat.
   */
  private vortex(level: number, height: number, surfaceY: number): Vortex | null {
    if (!this.stirring || level <= 0) return null;
    const free = (this.stirring.tipSpeedMS ** 2 / (2 * 9.81)) * UNITS_PER_M;
    const half = (this.glass.right(surfaceY) - this.glass.left(surfaceY)) / 2;
    return {
      depth: Math.min(height * 0.72, free) * level,
      radius: Math.max(2.5, Math.min(half * 0.34, (this.stirring.barLengthM * UNITS_PER_M) / 3)),
      turn: this.spin,
      strength: level,
    };
  }

  private bar(level: number): LiquidPicture["bar"] {
    if (!this.stirring) return null;
    const floor = this.glass.right(this.geometry.by - 4) - this.glass.left(this.geometry.by - 4);
    return {
      half: Math.min(floor * 0.32, (this.stirring.barLengthM * UNITS_PER_M) / 2 || 12),
      turn: this.spin,
      sweep: ((2 * Math.PI * this.stirring.rpm) / 60) * STEP * level,
    };
  }

  /** Where in the pour the vessel is; for tests and the figure's classes. */
  get carrying(): boolean { return this.out !== null || this.outs.length > 0; }
}

export { CARRY_MS };
