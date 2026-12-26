/**
 * One pour, as a function of time.
 *
 * The engine books a transfer in an instant: a fraction of one vessel's
 * liquid is now in another. This is the picture between those two states.
 * What is poured, from what, into what and in which colour are the engine's;
 * the hand that carries the glass, how long it takes and the shape of the
 * falling stream are presentation, and nothing here is reported back.
 *
 * Every function takes the same clock, so the source, the stream and the
 * target cannot drift apart however many components draw them.
 */

import type { Glassware } from "../glassware";
import { areaAtHeight, outlineOf, pouringTilt, shownHeight, type Point } from "./liquidShape";
import { profileFor } from "./glassProfile";

/** Lift, cross and tip until the liquid stands at the lip. */
export const CARRY_MS = 640;
export const RETURN_MS = 560;
const TIP_AT_MS = CARRY_MS * 0.25;
const UNTIL_UPRIGHT_MS = RETURN_MS * 0.8;
export const MIN_RUN_MS = 700;
export const MAX_RUN_MS = 1500;
/** Longest pour from lift to rest; `EFFECT_WINDOW_MS.pour` is this number. */
export const POUR_MS = CARRY_MS + MAX_RUN_MS + RETURN_MS;

/** Fall on screen, drawing units per second². Slower than life, so the
 *  stream can be seen to arrive before the level starts to climb. */
const GRAVITY = 1500;
const LIP_SPEED = 46;
const LIP_DRIFT = 15;

const clamp01 = (t: number): number => Math.max(0, Math.min(1, t));
export const smooth = (t: number): number => { const c = clamp01(t); return c * c * (3 - 2 * c); };

export interface PourPlan {
  /** Which rim it leaves by: 1 is the right one. */
  side: 1 | -1;
  /** The lip, in the source's own drawing. */
  lip: Point;
  /** The source walls rotate about that lip. */
  outline: readonly Point[];
  beforeL: number;
  /** Litres that leave. */
  movedL: number;
  runMs: number;
  /** Stream width at the lip, drawing units. */
  width: number;
  totalMs: number;
  /** Signed tilt at which the liquid stands at the lip, sampled over the run. */
  tilts: number[];
}

const TILT_SAMPLES = 24;

export function pourPlan(geometry: Glassware, beforeL: number, fraction: number, side: 1 | -1): PourPlan {
  const glass = profileFor(geometry);
  const outline = outlineOf(geometry);
  const lip: Point = [side === 1 ? glass.rimRight : glass.rimLeft, glass.rimY];
  const movedL = beforeL * clamp01(fraction);
  // A bigger pour takes longer, but not in proportion: it also runs faster.
  const share = clamp01(movedL / geometry.fullAtL);
  const runMs = MIN_RUN_MS + (MAX_RUN_MS - MIN_RUN_MS) * Math.sqrt(share);
  const tilts = Array.from({ length: TILT_SAMPLES + 1 }, (_, i) =>
    pouringTilt(outline, lip, areaAtHeight(geometry, glass, shownHeight(geometry, beforeL, beforeL - movedL, i / TILT_SAMPLES)), side));
  return {
    side,
    lip,
    outline,
    beforeL,
    movedL,
    runMs,
    width: Math.min(9, 1.5 + 15 * Math.sqrt(Math.max(0, movedL))),
    totalMs: CARRY_MS + runMs + RETURN_MS,
    tilts,
  };
}

/** Share of the poured liquid that has left the lip. */
export function poured(plan: PourPlan, ms: number): number {
  const t = clamp01((ms - CARRY_MS) / plan.runMs);
  // Gentle at both ends: a stream starts as a trickle and stops as one.
  return t * t * (3 - 2 * t) * 0.6 + t * 0.4;
}

/** 0 at rest on the bench, 1 held over the target. */
export function carried(plan: PourPlan, ms: number): number {
  const back = ms - CARRY_MS - plan.runMs;
  return back <= 0 ? smooth(ms / (CARRY_MS * 0.8)) : 1 - smooth((back - RETURN_MS * 0.12) / (RETURN_MS * 0.88));
}

/** Radians, clockwise. */
export function tilt(plan: PourPlan, ms: number): number {
  const back = ms - CARRY_MS - plan.runMs;
  if (back > 0) return plan.tilts[TILT_SAMPLES]! * (1 - smooth(back / UNTIL_UPRIGHT_MS));
  if (ms < CARRY_MS) return plan.tilts[0]! * smooth((ms - TIP_AT_MS) / (CARRY_MS - TIP_AT_MS));
  const at = poured(plan, ms) * TILT_SAMPLES;
  const i = Math.min(TILT_SAMPLES - 1, Math.floor(at));
  return plan.tilts[i]! + (plan.tilts[i + 1]! - plan.tilts[i]!) * (at - i);
}

export function sourceVolume(plan: PourPlan, ms: number): number {
  return plan.beforeL - plan.movedL * poured(plan, ms);
}

/** Milliseconds for the stream to fall `distance` target units. */
export function fallMs(distance: number): number {
  const d = Math.max(0, distance);
  return (1000 * (Math.sqrt(LIP_SPEED * LIP_SPEED + 2 * GRAVITY * d) - LIP_SPEED)) / GRAVITY;
}

/** Share of the poured liquid that has reached the target. */
export function landed(plan: PourPlan, ms: number, distance: number): number {
  return poured(plan, ms - fallMs(distance));
}

export function resting(plan: PourPlan, ms: number): boolean {
  return ms >= plan.totalMs;
}

/** How far the stream wanders sideways on its way down `distance` units. */
export function drift(distance: number): number {
  return (LIP_DRIFT * fallMs(distance)) / 1000;
}

/**
 * Largest allowed y coordinate of the upper glass's pivot. The gap between
 * two straight segments is linear along x, so its minimum is at a vertex of
 * one of them. Check both ways, allowing for the thickness of both walls.
 */
function lipLimit(upper: readonly Point[], lower: readonly Point[], margin: number): number {
  let limit = Infinity;
  const check = (vertices: readonly Point[], edges: readonly Point[], sign: number) => {
    for (const [x, y] of vertices) {
      for (let i = 0, j = edges.length - 1; i < edges.length; j = i++) {
        const [ax, ay] = edges[j]!, [bx, by] = edges[i]!;
        if (x + margin < Math.min(ax, bx) || x - margin > Math.max(ax, bx)) continue;
        const left = ax === bx ? 0 : clamp01((x - margin - ax) / (bx - ax));
        const right = ax === bx ? 1 : clamp01((x + margin - ax) / (bx - ax));
        limit = Math.min(limit, sign * (ay + left * (by - ay) - y), sign * (ay + right * (by - ay) - y));
      }
    }
  };
  check(upper, lower, 1);
  check(lower, upper, -1);
  return limit - margin;
}

/**
 * Place the moving glass in the target's drawing units. Hold the lip still
 * while liquid leaves, so one fall time locates the stream and the splash.
 * The body of a full glass can hang well below the lip at its first tilt.
 */
export function pourRoute(plan: PourPlan, target: Glassware, start: Point, scale: number, surfaceY: number, clipY: number) {
  const glass = profileFor(target);
  const receiver = outlineOf(target);
  // Inner silhouette to outer edge of the glass stroke, at each scale.
  const margin = 2.5 * (1 + scale);
  const rotated = (x: number, angle: number): Point[] => {
    const c = Math.cos(angle) * scale, s = Math.sin(angle) * scale;
    return plan.outline.map(([u, v]) => {
      const dx = u - plan.lip[0], dy = v - plan.lip[1];
      return [x + c * dx - s * dy, s * dx + c * dy];
    });
  };
  const rim = glass.rimY - 9;
  const mouth = glass.rimRight - glass.rimLeft;
  const aim = (lean: number) => {
    const x = (glass.rimLeft + glass.rimRight) / 2 - plan.side * lean;
    let y = rim;
    let highest = 0;
    // Sample by angle. A full flask can rotate through most of its arc
    // before even the first volume sample has left it.
    const first = plan.tilts[0]!;
    const turn = plan.tilts[TILT_SAMPLES]! - first;
    for (let i = 0; i <= TILT_SAMPLES; i += 1) {
      const angle = first + turn * i / TILT_SAMPLES;
      const body = rotated(x, angle);
      y = Math.min(y, lipLimit(body, receiver, margin));
      for (const [, dy] of body) highest = Math.min(highest, dy);
    }
    return { x, y, top: y + highest };
  };
  const near = Math.max(0, (mouth - plan.width) / 2 - 1);
  const lean = Math.min(drift(surfaceY - rim), near);
  let hold = aim(lean);
  // An extra lift also lengthens the fall. Compensate for the additional
  // drift before fixing the lip, particularly over a rounded tube floor.
  const offset = Math.min(drift(surfaceY - hold.y), near);
  if (offset > lean) hold = aim(offset);
  // On a short bench the back of a raised glass may leave the picture.
  // Approach the nearer edge while keeping the whole stream inside the rim.
  if (hold.top < clipY && near > offset) {
    const alternative = aim(near);
    if (alternative.top > hold.top) hold = alternative;
  }
  const { x, y } = hold;
  // Two rows can put the source directly below the target. Slide it to
  // the side while it is still upright, before lifting it past the rim.
  const upright = rotated(start[0], 0);
  const stacked = start[1] > lipLimit(upright, receiver, margin);
  const edge = Math.min(...receiver.map(([u]) => u * plan.side));
  const reach = Math.max(...upright.map(([u]) => (u - start[0]) * plan.side));
  const beside = stacked ? (edge - margin - reach - 1) * plan.side : start[0];
  const begin = stacked ? TIP_AT_MS : 0;
  const back = CARRY_MS + plan.runMs;
  const end = stacked ? back + UNTIL_UPRIGHT_MS : plan.totalMs;
  const pose = (ms: number) => {
    const over = stacked
      ? smooth(ms < back ? (ms - begin) / (CARRY_MS - begin) : (end - ms) / (end - back))
      : carried(plan, ms);
    const at = beside + (x - beside) * over;
    const up = smooth(over * 1.35);
    const lift = start[1] + (y - start[1]) * up - 10 * Math.sin(Math.PI * over);
    return { x: at, y: lift, angle: tilt(plan, ms) };
  };
  // Lift before the two walls meet. Clamping per frame alone would jerk a
  // broad shoulder upwards as soon as it crossed a narrow rim.
  const arc = (begin: number, duration: number) => {
    const bumps: { at: number; height: number }[] = [];
    for (let i = 1; i < TILT_SAMPLES; i += 1) {
      const at = i / TILT_SAMPLES;
      const p = pose(begin + at * duration);
      const height = p.y - lipLimit(rotated(p.x, p.angle), receiver, margin);
      if (height > 0) bumps.push({ at, height });
    }
    return (ms: number) => {
      const t = (ms - begin) / duration;
      const p = pose(ms);
      let rise = 0;
      for (const { at, height } of bumps) {
        rise = Math.max(rise, height * smooth(t < at ? t / at : (1 - t) / (1 - at)));
      }
      // A long diagonal carry can cross a narrow rim between samples.
      const limit = lipLimit(rotated(p.x, p.angle), receiver, margin);
      return { ...p, y: Math.min(p.y - rise, limit) };
    };
  };
  const approach = arc(begin, CARRY_MS - begin);
  const retract = arc(back, end - back);
  const frame = (ms: number) => {
    if (ms <= 0 || ms >= plan.totalMs) return { x: start[0], y: start[1], angle: 0 };
    if (ms < begin || ms > end) {
      const t = ms < begin ? ms / begin : (plan.totalMs - ms) / (plan.totalMs - end);
      return { x: start[0] + (beside - start[0]) * smooth(t), y: start[1], angle: 0 };
    }
    if (ms < CARRY_MS) return approach(ms);
    if (ms > back) return retract(ms);
    return { x, y, angle: tilt(plan, ms) };
  };
  return { lipAt: { x, y }, frame };
}

export interface StreamPoint { x: number; y: number; half: number }

/**
 * The stream itself, from the lip (0, 0) downwards in target units. It is
 * thinner where it falls faster, because the same litres pass every height;
 * it lets go of the lip when the pour ends and its tail falls after it.
 */
export function stream(plan: PourPlan, ms: number, distance: number): StreamPoint[] {
  const since = ms - CARRY_MS;
  const head = Math.min(1, since / Math.max(1, fallMs(distance)));
  const tail = Math.max(0, (since - plan.runMs) / Math.max(1, fallMs(distance)));
  if (since <= 0 || tail >= 1 || !(plan.movedL > 0)) return [];
  const total = fallMs(distance) / 1000;
  const steps = 18;
  const points: StreamPoint[] = [];
  for (let i = 0; i <= steps; i += 1) {
    const s = tail + ((head - tail) * i) / steps;
    const t = s * total;
    const speed = LIP_SPEED + GRAVITY * t;
    const y = LIP_SPEED * t + (GRAVITY * t * t) / 2;
    // The liquid at this height left the lip `t` ago, at that moment's flow.
    const left = clamp01((since / 1000 - t) / (plan.runMs / 1000));
    const flow = 0.45 + 0.55 * Math.sin(Math.PI * left);
    const ripple = 1 + 0.16 * s * Math.sin(y * 0.24 - since * 0.031) + 0.08 * s * Math.sin(y * 0.61 - since * 0.047);
    points.push({
      x: plan.side * LIP_DRIFT * t,
      y,
      half: Math.max(0.32, (plan.width / 2) * Math.sqrt((LIP_SPEED / speed) * flow) * ripple),
    });
  }
  return points;
}
