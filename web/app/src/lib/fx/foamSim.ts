/**
 * Bubble dynamics for the foam head and for foam that has left the glass.
 *
 * What the engine owns and what this owns are kept apart. The engine says
 * how much foam there is (`foam.volume_liters`, `foam.overflow_liters`), how
 * long it lives and what colour it is. This module decides only how that
 * much foam gets to where it stands: bubbles nucleate at the liquid line,
 * grow, crowd each other up the real glass profile, bulge over the rim,
 * slide down the outside and heap on the bench. The total bubble area is
 * servoed to the area the scene asks for, so the picture settles on the
 * engine's answer and never on one of its own. Bubble SIZE is presentation:
 * the engine does not model it and nothing here feeds back.
 *
 * The method is position-based dynamics on polydisperse discs. It is
 * deterministic (fixed step, seeded generator), so a replay draws the same
 * foam and the tests can assert on it.
 */

import { advanceFront, type FoamFront } from "./foamFront";
import { mulberry32 } from "../random";
import { drainedShare, filmMobility, runoffWalls, type RunoffWalls } from "./foamRunoff";
import type { GlassProfile } from "./glassProfile";

export const FOAM_STEP_S = 1 / 60;
export const MAX_FOAM_BUBBLES = 1500;
/**
 * Share of a head's area its discs cover, before the head itself has been
 * measured. The renderer draws the power cells of the discs, which close the
 * gaps, so the drawn area is the disc area divided by this. A head packs
 * tighter in a narrow neck than in a wide beaker, so the simulation measures
 * its own packing as it goes: the HEIGHT the engine asked for is the claim.
 */
export const FOAM_PACKING = 0.9;

const MIN_MEAN_RADIUS = 0.95;
const MAX_MEAN_RADIUS = 2.1;
const ITERATIONS = 7;
const MAX_SPEED = 150;
/** Foam weighs next to nothing where it floats and falls slowly in air. */
const GRAVITY_INSIDE = 26;
const GRAVITY_OUTSIDE = 80;
/** Effective deceleration of an emerging column, including film losses. */
const JET_DECELERATION = 120;
/** Allow room above the supported column for its crest in the FX canvas. */
const MAX_LIFT = 50;

/** Give older foam fewer, broader cells. Squared radius grows with the
 * drained share over the first model half-life. This is a visual scale, shared
 * with the SVG, not a measured diameter or a second loss of gas. */
export function foamCellScale(age: number): number {
  return Math.sqrt(1 + 1.5 * drainedShare(age));
}

/** A crest needs both momentum and enough foam to fill its cross-section. */
export function foamLift(exitSpeed: number, spillArea: number, width: number): number {
  return Math.min(MAX_LIFT, exitSpeed * exitSpeed / (2 * JET_DECELERATION), spillArea / Math.max(2, width));
}

/**
 * How tall a head can stand on its rim before it gives way, as a share of
 * the mouth's half-width. A pint keeps a collar; a column does not.
 */
const STANDING_SHARE = 0.3;
/** Sideways pull on foam standing above that, per unit of excess height. */
const SLUMP = 165;

export interface FoamTarget {
  /** Projection from the current liquid level up to the requested head. */
  fill?: FoamFront;
  /** Restart after a replay or an intervening empty vessel in a script. */
  replay?: number;
  /** Identifies the dose, independently of how often it is replayed. */
  pulseId?: number;
  /** Previous height in drawing units if no live state was captured. */
  startHeight?: number;
  /** y of the liquid line the head floats on. */
  surfaceY: number;
  /** Area of foam to hold inside the glass, square user units. */
  insideArea: number;
  /** Area of foam to hold outside it. */
  spillArea: number;
  /** Drawn increment available to the latest pulse, even on a fresh replay. */
  pulseArea?: number;
  /** Initial speed through the opening, viewBox units per screen second. */
  exitSpeed?: number;
  /** Time constant with which gas arrives, seconds. */
  riseSeconds: number;
  /** 0 freshly made … 1 a half-life or more old. Drives coarsening and wall contact. */
  age: number;
}

export class FoamSim {
  readonly capacity = MAX_FOAM_BUBBLES + 64;
  readonly x = new Float32Array(this.capacity);
  readonly y = new Float32Array(this.capacity);
  /** Current radius; grows to `rest`, shrinks to nothing when popping. */
  readonly r = new Float32Array(this.capacity);
  readonly rest = new Float32Array(this.capacity);
  /** Stable per-bubble random number, for shading. */
  readonly tag = new Float32Array(this.capacity);
  /** Low-frequency lump the bubble was born into, for billowed shading. */
  readonly lump = new Float32Array(this.capacity);
  /** 1 while inside the glass, 0 once it has gone over the rim. */
  readonly inside = new Uint8Array(this.capacity);
  count = 0;
  /** Seconds simulated. */
  time = 0;
  /** Bubble area currently asked for; follows the target with a lag. */
  goalArea = 0;
  /** Largest bubble displacement in the last step, user units per second. */
  speed = 0;

  private readonly vx = new Float32Array(this.capacity);
  private readonly vy = new Float32Array(this.capacity);
  private readonly px = new Float32Array(this.capacity);
  private readonly py = new Float32Array(this.capacity);
  private readonly dying = new Uint8Array(this.capacity);
  private readonly emerged = new Int32Array(this.capacity);
  private pairs = new Int32Array(this.capacity * 24);
  private pairCount = 0;
  private readonly heads: Int32Array;
  private readonly next = new Int32Array(this.capacity);
  private rand: ReturnType<typeof mulberry32>;
  /** Measured disc share of this head, see `measurePacking`. */
  private packing = FOAM_PACKING;
  private stepCount = 0;
  private quiet = 0;
  /** Seconds since the target last moved. */
  private calm = 0;
  private coalesceDebt = 0;
  /** Spill still available to drive a column. Returning foam cannot recharge it. */
  private feedArea = 0;
  private initialFeedArea = 0;
  private lastReplay?: number;
  private before?: ReturnType<FoamSim["snapshot"]>;
  private target: FoamTarget = { surfaceY: 127, insideArea: 0, spillArea: 0, riseSeconds: 1, age: 0 };
  private meanRadius = MIN_MEAN_RADIUS;

  /** Lateral reach of the bench drawn around the glass. */
  readonly minX: number;
  readonly maxX: number;
  private readonly walls: RunoffWalls;
  private static readonly CELL = 5;
  private static readonly COLS = 48;
  private static readonly ROWS = 48;

  constructor(
    readonly glass: GlassProfile,
    /** y of the bench top the glass stands on. */
    private footingY: number,
    private readonly seed = 1,
    private readonly reach = 44,
  ) {
    this.rand = mulberry32(seed);
    this.heads = new Int32Array(FoamSim.COLS * FoamSim.ROWS);
    this.walls = runoffWalls(glass);
    this.minX = this.walls.minX - reach;
    this.maxX = this.walls.maxX + reach;
  }

  get benchY(): number { return this.footingY; }
  set benchY(y: number) {
    if (this.footingY === y) return;
    this.footingY = y;
    // Adding or removing a stand moves the bench relative to the glass.
    // A settled pool needs to find its support again.
    if (this.target.spillArea > 0) { this.quiet = 0; this.calm = 0; }
  }

  /** Only the last dose is replayable. Save the occupied slots, never the
   * collision grid, temporary buffers or a chain of previous checkpoints. */
  private snapshot(pulseId: number) {
    const { count, time, goalArea, speed, packing, stepCount, quiet, calm, coalesceDebt, target } = this;
    return {
      pulseId, state: this.rand.state(), benchY: this.benchY,
      scalars: { count, time, goalArea, speed, packing, stepCount, quiet, calm, coalesceDebt, target },
      arrays: this.persistentArrays().map(a => a.slice(0, count)),
    };
  }

  private persistentArrays() {
    return [this.x, this.y, this.vx, this.vy, this.r, this.rest, this.inside, this.dying, this.tag, this.lump];
  }

  /** Capture the frame BEFORE applying a new target. For a second dose
   * retain the old foam and its motion, but only the new dose supplies a
   * fresh impulse. A cleared glass and a different dose cannot inherit it. */
  forReplay(replay?: number, pulseId?: number): FoamSim {
    if (replay === undefined) {
      if (pulseId !== undefined && pulseId !== this.before?.pulseId) this.before = this.snapshot(pulseId);
      return this;
    }
    if (replay === this.lastReplay) return this;
    const fresh = new FoamSim(this.glass, this.benchY, this.seed, this.reach);
    fresh.lastReplay = replay;
    const saved = this.before;
    if (saved && saved.pulseId === pulseId && replay !== pulseId) {
      Object.assign(fresh, saved.scalars);
      fresh.persistentArrays().forEach((a, i) => a.set(saved.arrays[i]!));
      fresh.rand = mulberry32(saved.state);
      fresh.before = saved;
      if (saved.benchY !== this.benchY) fresh.quiet = fresh.calm = 0;
    }
    return fresh;
  }

  setTarget(target: FoamTarget): void {
    const insideArea = target.surfaceY <= this.glass.rimY ? 0 : Math.max(0, target.insideArea);
    const spillArea = Math.max(0, target.spillArea);
    const total = insideArea + spillArea;
    if (
      target.surfaceY !== this.target.surfaceY
      || insideArea !== this.target.insideArea || spillArea !== this.target.spillArea
    ) { this.quiet = 0; this.calm = 0; }
    const change = spillArea - this.target.spillArea;
    const loading = this.count === 0 && this.target.insideArea + this.target.spillArea === 0;
    if (total === 0) this.before = undefined;
    // On a slow display the UI effect can expire while the front is still
    // below the rim. Only the simulation knows how much has actually gone
    // through. An identical inventory keeps that motion until it is spent.
    // A restored scene starts with no feed, and any withdrawal still wins.
    if (change === 0 && insideArea === this.target.insideArea
      && this.feedArea > 0 && target.pulseArea === 0) {
      target = { ...target, pulseArea: this.target.pulseArea,
        exitSpeed: this.target.exitSpeed, riseSeconds: this.target.riseSeconds };
    }
    if (change > 0) {
      // A settled pool supplies neither thrust nor drag to a new burst.
      // Re-rendering the same plan must never refill a spent pulse.
      this.feedArea = Math.min(target.pulseArea ?? spillArea, this.feedArea + change);
      this.initialFeedArea = this.feedArea;
    } else if (target.pulseArea === 0 || (change < 0 && target.pulseArea === undefined)) {
      this.feedArea = 0;
    } else if (change < 0) {
      // The clock measured drainage during a live burst. Subtract the
      // loss without cancelling or replenishing the unspent impulse.
      this.feedArea = Math.max(0, this.feedArea + change);
    }
    if (spillArea === 0 && change < 0) {
      // The outlet closed or the foam subsided. Do not pour old spill
      // back into the vessel, even if the total drawn area stayed equal.
      for (let i = this.count - 1; i >= 0; i -= 1) {
        if (!this.inside[i] || this.y[i]! < this.glass.rimY) this.remove(i);
      }
      this.goalArea = Math.min(this.goalArea, this.area());
    }
    if (spillArea === 0 && target.surfaceY <= this.glass.rimY) {
      this.count = 0;
      this.goalArea = 0;
    }
    // At fixed projected area N·r² is constant. A change in model age
    // therefore determines how many mergers are due, even after the
    // animation has gone to sleep. Spend that change once. Draining away
    // half the head also discards half its outstanding mergers.
    const scale = foamCellScale(target.age);
    if (!total || !this.count || target.age < this.target.age) {
      this.coalesceDebt = 0;
    } else if (target.age > this.target.age || total < this.target.insideArea + this.target.spillArea) {
      if (target.age > this.target.age) {
        let live = 0;
        for (let i = 0; i < this.count; i++) if (!this.dying[i]) live++;
        const ratio = foamCellScale(this.target.age) / scale;
        this.coalesceDebt += Math.max(0, live - this.coalesceDebt) * (1 - ratio * ratio);
      }
      if (total < this.goalArea) this.coalesceDebt *= total / this.goalArea;
      if (this.coalesceDebt >= 1) this.quiet = this.calm = 0;
    }
    this.target = { ...target, insideArea, spillArea };
    // As fine as the bubble budget allows, so a trace of foam and a flood
    // are both foam and neither is a handful of circles.
    const wanted = Math.sqrt((total * this.packing) / (Math.PI * MAX_FOAM_BUBBLES * 0.86));
    this.meanRadius = Math.min(MAX_MEAN_RADIUS, Math.max(MIN_MEAN_RADIUS, wanted * 1.04) * scale);
    if (loading && target.startHeight !== undefined && total > 0) {
      const height = Math.min(Math.max(0, target.startHeight), Math.max(0, target.surfaceY - this.glass.rimY));
      const outside = Math.max(0, spillArea - (target.pulseArea ?? spillArea));
      if (height || outside) this.restoreHead(height, outside);
    }
  }

  /** A late first paint (e.g. returning from reduced motion) has no live
   * checkpoint. Pack rows directly into the recorded head and down the
   * walls instead of simulating a second eruption to manufacture it. */
  private restoreHead(height: number, outside: number): void {
    const { glass, target } = this;
    const top = target.surfaceY - height;
    const inside = Math.min(target.insideArea, glass.areaBetween(top, target.surfaceY));
    this.goalArea = inside + outside;
    if (this.goalArea <= 0) return;
    const spacing = 2 * this.meanRadius;
    const rows = Math.max(1, Math.round(height / spacing));
    // Keep room for the incoming dose and avoid a partial last row.
    const budget = Math.min(MAX_FOAM_BUBBLES, Math.max(1,
      Math.round(this.goalArea * this.packing / (Math.PI * this.meanRadius ** 2))));
    const inner = Math.round(budget * inside / this.goalArea);
    let remaining = inner, remainingArea = inside;
    for (let i = 0; i < rows && remaining > 0; i++) {
      const bottom = target.surfaceY - height * i / rows;
      const y = bottom - .5 * height / rows;
      const share = glass.areaBetween(bottom - height / rows, bottom);
      const n = i === rows - 1 ? remaining : Math.min(remaining,
        Math.round(remaining * share / Math.max(1e-8, remainingArea)));
      const l = glass.left(y), width = glass.right(y) - l;
      for (let j = 0; j < n; j++) {
        const radius = Math.sqrt(inside * this.packing / (Math.PI * inner));
        this.spawn(l + width * (j + .35 + .3 * this.rand()) / n, y, radius, Math.min(radius, height / 2));
      }
      remaining -= n;
      remainingArea -= share;
    }
    const outer = budget - inner;
    if (!outer) return;
    const radius = Math.sqrt(outside * this.packing / (Math.PI * outer));
    const pitch = 1.9 * radius;
    const drop = Math.max(0, this.benchY - glass.rimY - radius);
    const down = Math.max(1, Math.ceil(drop / pitch));
    const across = Math.min(3, Math.ceil(outer / (2 * down)));
    const columns = Math.max(1, Math.floor((this.reach - 2 * radius) / pitch) - across);
    for (let i = 0; i < outer; i++) {
      const side = i % 2 ? 1 : -1;
      const wall = side < 0 ? this.walls.left : this.walls.right;
      const slot = Math.floor(i / 2);
      const pool = slot - down * across;
      const y = pool < 0 ? glass.rimY + Math.floor(slot / across) * pitch
        : this.benchY - radius - Math.floor(pool / columns) * pitch;
      const offset = (pool < 0 ? slot % across : across + pool % columns) * pitch;
      this.spawn(wall(y, radius) + side * offset, y, radius, radius);
      this.inside[this.count - 1] = 0;
    }
  }

  /** Drawn foam area right now. */
  area(): number {
    let sum = 0;
    for (let i = 0; i < this.count; i += 1) sum += this.rest[i]! * this.rest[i]!;
    return (sum * Math.PI) / this.packing;
  }

  /** Drawn foam area outside the glass, which is what the rim let go. */
  spilledArea(): number {
    let sum = 0;
    for (let i = 0; i < this.count; i += 1) if (!this.inside[i]) sum += this.rest[i]! * this.rest[i]!;
    return (sum * Math.PI) / this.packing;
  }

  /** True once nothing moves and nothing is owed: the clock may stop. */
  get settled(): boolean {
    return this.quiet > 40;
  }

  private spawn(x: number, y: number, rest: number, r: number): void {
    if (this.count >= this.capacity) return;
    const i = this.count++;
    this.x[i] = x;
    this.y[i] = y;
    this.vx[i] = 0;
    this.vy[i] = 0;
    this.rest[i] = rest;
    this.r[i] = r;
    this.tag[i] = this.rand();
    // Two slow oscillators: bubbles born together share a billow, and carry
    // it with them wherever the foam goes.
    this.lump[i] = 0.5
      + 0.25 * Math.sin(this.time * 5.1 + x * 0.21)
      + 0.25 * Math.sin(this.time * 3.3 - x * 0.13 + 1.7);
    this.inside[i] = 1;
    this.dying[i] = 0;
  }

  private remove(i: number): void {
    const last = --this.count;
    if (i === last) return;
    for (const a of [this.x, this.y, this.vx, this.vy, this.r, this.rest, this.tag, this.lump]) a[i] = a[last]!;
    this.inside[i] = this.inside[last]!;
    this.dying[i] = this.dying[last]!;
  }

  /** A log-normal draw: foam has many small bubbles and a few large ones. */
  private drawRadius(): number {
    const u = Math.max(1e-6, this.rand());
    const z = Math.sqrt(-2 * Math.log(u)) * Math.cos(2 * Math.PI * this.rand());
    return this.meanRadius * Math.max(0.5, Math.min(2.2, Math.exp(z * .24)));
  }

  /** Compare the discs in the glass with the glass they fill. */
  private measurePacking(): void {
    if (this.count < 120) return;
    const { glass } = this;
    const top = Math.max(glass.rimY, this.headTop());
    const room = glass.areaBetween(top, this.target.surfaceY);
    if (room < 200) return;
    let discs = 0;
    for (let i = 0; i < this.count; i += 1) {
      if (this.inside[i] && this.y[i]! >= top) discs += this.r[i]! * this.r[i]!;
    }
    const seen = Math.max(0.8, Math.min(1.25, (discs * Math.PI) / room));
    this.packing += (seen - this.packing) * 0.12;
  }

  private produce(dt: number): number {
    const total = this.target.insideArea + this.target.spillArea;
    // First-order arrival: fast at first, easing out, like the gas itself.
    const follow = -Math.expm1(-dt / Math.max(0.05, this.target.riseSeconds));
    this.goalArea = advanceFront(this.goalArea, this.target, follow);
    if (Math.abs(total - this.goalArea) < 0.6) this.goalArea = total;
    let have = 0;
    let through = 0;
    let outside = 0;
    let emergedCount = 0;
    for (let i = 0; i < this.count; i += 1) {
      if (this.dying[i]) continue;
      const area = this.rest[i]! * this.rest[i]!;
      have += area;
      if (!this.inside[i]) outside += area;
      if (!this.inside[i] || this.y[i]! < this.glass.rimY) {
        through += area;
        this.emerged[emergedCount++] = i;
      }
    }
    have = (have * Math.PI) / this.packing;
    through = (through * Math.PI) / this.packing;
    outside = (outside * Math.PI) / this.packing;

    const surface = this.target.surfaceY;
    let owed = this.goalArea - have;
    let births = 0;
    const smallest = (Math.PI * MIN_MEAN_RADIUS * MIN_MEAN_RADIUS * 0.3) / this.packing;
    // At rest a fraction of a bubble can be the entire remaining film.
    // Adjust the last fraction without another cycle of births and pops.
    const finished = this.goalArea === total;
    if (finished && total > 0 && have > 0 && Math.abs(owed) <= smallest) {
      const factor = Math.sqrt(total / have);
      if (Math.abs(factor - 1) > 1e-7) {
        for (let i = 0; i < this.count; i++) if (!this.dying[i]) this.rest[i]! *= factor;
      }
      owed = 0;
    }
    // A final random draw can overshoot by several bubble areas, especially
    // in aged foam. Limit the last birth to the gas still owed.
    const trace = total > 0 && total <= smallest && this.goalArea <= smallest;
    while ((owed > smallest || (trace && this.count === 0)) && births < 26 && this.count < MAX_FOAM_BUBBLES) {
      const draw = trace ? Math.sqrt(total * this.packing / Math.PI) : this.drawRadius();
      const rest = finished ? Math.min(draw, Math.sqrt(owed * this.packing / Math.PI)) : draw;
      const y = surface - rest * (0.5 + this.rand() * 1.6);
      const l = this.glass.left(y) + rest;
      const w = Math.max(0, this.glass.right(y) - rest - l);
      this.spawn(l + this.rand() * w, y, rest, rest * 0.3);
      owed -= (Math.PI * rest * rest) / this.packing;
      births += 1;
    }
    if (births === 0 && owed > smallest && this.count >= MAX_FOAM_BUBBLES) {
      // The budget is spent: the head swells instead of multiplying.
      const swell = Math.min(1.004, Math.sqrt(this.goalArea / Math.max(1, have)));
      for (let i = 0; i < this.count; i += 1) this.rest[i]! *= swell;
    }
    // Collapse: the engine says there is less foam now. Bubbles burst from
    // the free surface downward, which is where films drain first.
    // No foam means none: the last bubble is smaller than the accounting.
    if (this.goalArea <= 0) this.dying.fill(1, 0, this.count);
    // A receding spill must lose bubbles outside first. Otherwise a pile
    // on the bench can outlive half the head while the glass still spills.
    // Correct a changed split only for foam that really crossed the wall.
    // Mobile cells in the crown consume the drive, but counting them as a
    // deposited spill causes endless re-births as the collar undulates.
    let extra = through - this.target.spillArea;
    const replace = Math.min(outside - this.target.spillArea, this.target.insideArea - (have - outside));
    let shed = Math.max(-owed, replace * follow);
    while (extra > smallest && shed > smallest && emergedCount > 0) {
      const at = Math.floor(this.rand() * emergedCount);
      const i = this.emerged[at]!;
      this.emerged[at] = this.emerged[--emergedCount]!;
      this.dying[i] = 1;
      const area = Math.PI * this.rest[i]! * this.rest[i]! / this.packing;
      extra -= area;
      shed -= area;
    }
    for (let tries = 0; shed > smallest && tries < 24 && this.count > 0; tries += 1) {
      let pick = -1;
      let best = Infinity;
      for (let k = 0; k < 5; k += 1) {
        const i = Math.floor(this.rand() * this.count);
        // Highest first; spilled foam competes on equal terms.
        const score = this.inside[i] ? this.y[i]! : this.y[i]! - 30;
        if (!this.dying[i] && score < best) { best = score; pick = i; }
      }
      if (pick < 0) continue;
      this.dying[pick] = 1;
      shed -= (Math.PI * this.rest[pick]! * this.rest[pick]!) / this.packing;
    }
    // Let the *actual* head arriving at the rim start the flow. Until
    // then no drive is spent, even in a tall vessel with a long neck.
    const remaining = this.target.spillArea - through;
    this.feedArea = Math.max(0, Math.min(this.feedArea, remaining));
    if (this.feedArea === 0) return 0;
    // Let kinetic head decay with the fraction of spill still to emerge.
    return Math.max(0, this.target.exitSpeed ?? 0) * Math.sqrt(this.feedArea / this.initialFeedArea);
  }

  /** Spread a model step over a short animation. Only a shared film can
   * break. Broad-phase neighbours may still be separated by air. */
  private coalesce(dt: number): void {
    if (this.coalesceDebt < 1) return;
    let mergers = Math.min(Math.floor(this.coalesceDebt), Math.ceil(dt * this.count * .5));
    this.coalesceDebt -= mergers;
    // A sparse head may have no eligible contacts at all. Bound the work
    // and let unused slots expire rather than charging them to a new dose.
    if (!this.pairCount) return;
    for (let tries = mergers * 12; mergers > 0 && tries > 0; tries--) {
      const k = Math.floor(this.rand() * this.pairCount) * 2;
      const i = this.pairs[k]!;
      const j = this.pairs[k + 1]!;
      if (i >= this.count || j >= this.count || this.dying[i] || this.dying[j]) continue;
      if (this.inside[i] !== this.inside[j]) continue;
      const dx = this.x[i]! - this.x[j]!, dy = this.y[i]! - this.y[j]!;
      const reach = this.r[i]! + this.r[j]!;
      if (dx * dx + dy * dy > reach * reach) continue;
      const merged = Math.hypot(this.rest[i]!, this.rest[j]!);
      if (merged > MAX_MEAN_RADIUS * 1.7) continue;
      const [keep, drop] = this.rest[i]! >= this.rest[j]! ? [i, j] : [j, i];
      this.rest[keep] = merged;
      this.rest[drop] = 0;
      this.dying[drop] = 1;
      mergers--;
    }
  }

  private buildPairs(): void {
    const { CELL, COLS, ROWS } = FoamSim;
    const heads = this.heads.fill(-1);
    const col = (x: number) => Math.max(0, Math.min(COLS - 1, Math.floor((x + 60) / CELL)));
    const row = (y: number) => Math.max(0, Math.min(ROWS - 1, Math.floor((y + 90) / CELL)));
    for (let i = 0; i < this.count; i += 1) {
      const c = row(this.y[i]!) * COLS + col(this.x[i]!);
      this.next[i] = heads[c]!;
      heads[c] = i;
    }
    this.pairCount = 0;
    const limit = this.pairs.length / 2;
    for (let i = 0; i < this.count; i += 1) {
      const xi = this.x[i]!;
      const yi = this.y[i]!;
      const ri = this.r[i]!;
      const cx = col(xi);
      const cy = row(yi);
      for (let gy = Math.max(0, cy - 1); gy <= Math.min(ROWS - 1, cy + 1); gy += 1) {
        for (let gx = Math.max(0, cx - 1); gx <= Math.min(COLS - 1, cx + 1); gx += 1) {
          for (let j = heads[gy * COLS + gx]!; j >= 0; j = this.next[j]!) {
            if (j <= i) continue;
            const dx = this.x[j]! - xi;
            const dy = this.y[j]! - yi;
            const reach = (ri + this.r[j]!) * 1.35 + 0.2;
            if (dx * dx + dy * dy > reach * reach) continue;
            // The glass is between them: foam outside does not lean on
            // foam inside. Above the rim they are one mass.
            if (this.inside[i] !== this.inside[j]
              && yi > this.glass.rimY && this.y[j]! > this.glass.rimY) continue;
            if (this.pairCount >= limit) return;
            this.pairs[this.pairCount * 2] = i;
            this.pairs[this.pairCount * 2 + 1] = j;
            this.pairCount += 1;
          }
        }
      }
    }
  }

  /**
   * How far a bubble above the rim stands over the dome the mouth can
   * carry. Positive means the foam there is past its yield stress and flows.
   */
  private excess(x: number, y: number): number {
    const { rimLeft, rimRight, rimY } = this.glass;
    if (y >= rimY) return 0;
    const half = Math.max(1, (rimRight - rimLeft) / 2);
    const u = (x - (rimLeft + rimRight) / 2) / half;
    // A wide dish cannot support an arbitrarily high collar.
    const dome = Math.min(14, half) * STANDING_SHARE * Math.sqrt(Math.max(0, 1 - u * u));
    return Math.max(0, rimY - y - dome);
  }

  /** Foam with nothing to stand on or cling to flows whatever its speed. */
  private unsupported(i: number): boolean {
    const x = this.x[i]!;
    const y = this.y[i]!;
    if (this.excess(x, y) > 1) return true;
    if (this.inside[i] || y < this.glass.rimY) return false;
    const toGlass = x < 50 ? this.walls.left(y) - x : x - this.walls.right(y);
    return toGlass > 4 && y < this.benchY - 8;
  }

  private confine(i: number): void {
    const { glass, x, y, r } = this;
    const radius = r[i]!;
    const rim = glass.rimY;
    if (this.inside[i]) {
      if (y[i]! > this.target.surfaceY - radius) y[i] = this.target.surfaceY - radius;
      // Disc packing and a moving liquid level can squeeze the top row
      // through an opening even when the engine reports no overflow.
      if (this.target.spillArea === 0 && y[i]! < rim + radius) y[i] = rim + radius;
      if (y[i]! >= rim) {
        const l = glass.left(y[i]!) + radius;
        const rr = glass.right(y[i]!) - radius;
        if (l > rr) x[i] = (l + rr) / 2;
        else if (x[i]! < l) x[i] = l;
        else if (x[i]! > rr) x[i] = rr;
      } else if (x[i]! < glass.rimLeft || x[i]! > glass.rimRight) {
        this.inside[i] = 0;
      }
    }
    if (!this.inside[i]) {
      if (y[i]! < rim) {
        // Above the rim and drawn back over the mouth: part of the head
        // again, so it can sink back in as the foam subsides.
        if (x[i]! > glass.rimLeft + 0.6 && x[i]! < glass.rimRight - 0.6) this.inside[i] = 1;
      } else {
        // Resolve the floor first. A taper can be wider at the final y.
        y[i] = Math.min(y[i]!, this.benchY - radius);
        if (x[i]! < 50) x[i] = Math.min(x[i]!, this.walls.left(y[i]!, radius));
        else x[i] = Math.max(x[i]!, this.walls.right(y[i]!, radius));
      }
      // The drawn bench ends somewhere. The bound leans, so a heap that
      // reaches it has a foam's rounded front and not a cut face.
      const lean = radius + Math.min(20, Math.max(0, this.benchY - y[i]!) * 0.85);
      if (x[i]! < this.minX + lean) x[i] = this.minX + lean;
      else if (x[i]! > this.maxX - lean) x[i] = this.maxX - lean;
    }
  }

  step(dt = FOAM_STEP_S): void {
    this.time += dt;
    this.calm += dt;
    this.stepCount += 1;
    if (this.stepCount % 8 === 0 && this.calm < 9) this.measurePacking();
    const exitSpeed = this.produce(dt);
    const { x, y, vx, vy, px, py, r, rest, inside, dying, glass } = this;

    let popping = false;
    for (let i = this.count - 1; i >= 0; i -= 1) {
      if (dying[i]) {
        r[i] = r[i]! - dt * 9;
        if (r[i]! <= 0.05) { this.remove(i); continue; }
        popping = true;
      } else {
        r[i] = r[i]! + (rest[i]! - r[i]!) * (1 - Math.exp(-dt * 7));
      }
      if (this.target.spillArea === 0) {
        r[i] = Math.min(r[i]!, (this.target.surfaceY - glass.rimY) / 2);
      }
    }
    if (this.count === 0) {
      this.speed = 0;
      this.quiet = this.target.insideArea + this.target.spillArea === 0 ? this.quiet + 1 : 0;
      return;
    }

    const mid = (glass.rimLeft + glass.rimRight) / 2;
    const width = Math.max(2, glass.rimRight - glass.rimLeft);
    // The outlet supplies a cohesive plug. Give it only the height its
    // momentum (v²/2g) and the remaining cross-section of foam can support.
    const lift = foamLift(exitSpeed, this.feedArea, width);
    const film = filmMobility(this.target.age);
    // Let the plug accelerate over one relaxation length before the lip.
    // With only a two-unit switch a fresh head could miss the push while
    // an old collar already above the edge got it from the very first tick.
    const response = .05;
    const approach = exitSpeed * response;
    const coupling = 1 - Math.exp(-dt / response);
    for (let i = 0; i < this.count; i += 1) {
      px[i] = x[i]!;
      py[i] = y[i]!;
      const free = !inside[i];
      vy[i] = vy[i]! + (free || y[i]! < glass.rimY ? GRAVITY_OUTSIDE : GRAVITY_INSIDE) * dt;
      let drag = free ? 3.4 : 5;
      const above = glass.rimY - y[i]!;
      if (!free && lift > 0 && above > -2 - approach && above < lift) {
        const up = Math.sqrt(2 * JET_DECELERATION * (lift - Math.max(0, above)));
        const weight = Math.min(1, 1 + (above + 2) / approach);
        vy[i] = vy[i]! + (-up - vy[i]!) * coupling * weight;
      }
      const over = this.excess(x[i]!, y[i]!) - (free ? 0 : lift);
      if (over > 0) {
        // Weight above the rim pushes outward, hardest at the edge where
        // nothing holds the side of the column.
        const lean = (x[i]! - mid) * 2 / width;
        if (Math.abs(lean) < 0.98) {
          vx[i] = vx[i]! + Math.max(-1, Math.min(1, lean * 1.6)) * Math.min(12, over) * SLUMP * dt;
        } else {
          // Past the lip nothing carries it: it topples instead of stacking.
          vy[i] = vy[i]! + Math.min(14, over) * 16 * dt;
        }
      }
      if (free && y[i]! > glass.rimY) {
        const side = x[i]! < mid ? -1 : 1;
        const edge = side < 0 ? this.walls.left : this.walls.right;
        const gap = side * (x[i]! - edge(y[i]!, r[i]!));
        const wet = Math.max(1, r[i]!) * 1.5;
        if (y[i]! + r[i]! + vy[i]! * dt >= this.benchY) {
          // A falling strand spreads on impact. Dissipate part of the
          // downward momentum, then let friction arrest the puddle.
          drag = 7 / film.spread;
          const impact = Math.max(0, vy[i]! - GRAVITY_OUTSIDE * dt);
          vx[i] = side * Math.max(side * vx[i]! * .86, impact * .55);
        } else if (gap < wet) {
          // A wet film acts only across the last bubble or so of contact.
          // Project motion into the glass onto the tangent. Adhesion pulls
          // along the normal so it cannot tow foam uphill on a shoulder.
          const slope = edge(y[i]! + .5, r[i]!) - edge(y[i]! - .5, r[i]!);
          const normal2 = 1 + slope * slope;
          const approach = side * (vx[i]! - vy[i]! * slope);
          const pull = 170 * film.contact * dt * (1 - Math.max(0, gap) / wet);
          // Stop at contact even on a wall that slopes away. Pulling past
          // the wall then clipping x would brake the fall on every step.
          const correction = Math.max(-pull / Math.sqrt(normal2),
            -(approach + Math.max(0, gap) / dt) / normal2);
          vx[i] = vx[i]! + side * correction;
          vy[i] = vy[i]! - side * correction * slope;
          if (gap < r[i]! * .25) drag = 3.4 + 2.6 * film.contact;
        }
      }
      const keep = Math.exp(-drag * dt);
      vx[i] = vx[i]! * keep;
      vy[i] = vy[i]! * keep;
      const v = Math.hypot(vx[i]!, vy[i]!);
      if (v > MAX_SPEED) { vx[i] = (vx[i]! * MAX_SPEED) / v; vy[i] = (vy[i]! * MAX_SPEED) / v; }
      x[i] = x[i]! + vx[i]! * dt;
      y[i] = y[i]! + vy[i]! * dt;
    }

    this.buildPairs();
    const pairs = this.pairs;
    for (let iteration = 0; iteration < ITERATIONS; iteration += 1) {
      for (let k = 0; k < this.pairCount; k += 1) {
        const i = pairs[k * 2]!;
        const j = pairs[k * 2 + 1]!;
        let dx = x[j]! - x[i]!;
        let dy = y[j]! - y[i]!;
        const sum = r[i]! + r[j]!;
        let d2 = dx * dx + dy * dy;
        // Films flatten where bubbles press: they rest slightly overlapped.
        const contact = sum * 0.93;
        if (d2 < 1e-6) { dx = 0.01 * (this.tag[i]! - 0.5); dy = -0.01; d2 = dx * dx + dy * dy; }
        const d = Math.sqrt(d2);
        let push = 0;
        if (d < contact) push = (contact - d) * 0.5 * 0.82;
        else if (d < sum * 1.22) push = (contact - d) * 0.5 * 0.12; // cohesion
        if (push === 0) continue;
        const wi = r[j]! / sum;
        const nx = (dx / d) * push * 2;
        const ny = (dy / d) * push * 2;
        x[i] = x[i]! - nx * wi;
        y[i] = y[i]! - ny * wi;
        x[j] = x[j]! + nx * (1 - wi);
        y[j] = y[j]! + ny * (1 - wi);
      }
      for (let i = 0; i < this.count; i += 1) this.confine(i);
    }

    let fastest = 0;
    // Foam left alone sets: the yield speed climbs once the gas has stopped.
    const yieldSpeed = 2.2 + Math.max(0, this.calm - this.target.riseSeconds * 5) * 3;
    for (let i = 0; i < this.count; i += 1) {
      vx[i] = (x[i]! - px[i]!) / dt;
      vy[i] = (y[i]! - py[i]!) / dt;
    }
    // Viscosity between neighbours makes it flow as one paste.
    for (let k = 0; k < this.pairCount; k += 1) {
      const i = pairs[k * 2]!;
      const j = pairs[k * 2 + 1]!;
      const ax = (vx[j]! - vx[i]!) * 0.17;
      const ay = (vy[j]! - vy[i]!) * 0.17;
      vx[i] = vx[i]! + ax; vy[i] = vy[i]! + ay;
      vx[j] = vx[j]! - ax; vy[j] = vy[j]! - ay;
    }
    for (let i = 0; i < this.count; i += 1) {
      const v = Math.hypot(vx[i]!, vy[i]!);
      // Yield stress: below it foam is a solid, which is why it can stand.
      if (v < yieldSpeed && !(this.calm < 14 && this.unsupported(i))) { vx[i] = vx[i]! * 0.55; vy[i] = vy[i]! * 0.55; }
      if (v > fastest) fastest = v;
    }
    this.speed = fastest;
    this.coalesce(dt);
    const idle = !popping && this.coalesceDebt < 1 && Math.abs(this.goalArea - this.target.insideArea - this.target.spillArea) < 0.6
      && (fastest < 6 || this.calm > 14);
    this.quiet = idle ? this.quiet + 1 : 0;
  }

  /** y of the top of the head inside the glass: the 2nd percentile bubble. */
  headTop(): number {
    const tops: number[] = [];
    for (let i = 0; i < this.count; i += 1) if (this.inside[i]) tops.push(this.y[i]! - this.r[i]!);
    if (tops.length === 0) return this.target.surfaceY;
    tops.sort((a, b) => a - b);
    return tops[Math.floor(tops.length * 0.02)]!;
  }
}
