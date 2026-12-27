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
import { outlineOf, pouringTilt, type Point } from "./liquidShape";
import { profileFor, type GlassProfile } from "./glassProfile";
import { discharge, drift, fallMs, jetPath, peakDiameter, pourDuration, released, streamWidth, type AirAdmission, type FlowMaterial, type StreamPoint } from "./streamFlow";
export { drift, fallMs, type StreamPoint } from "./streamFlow";

/** Lift, cross and tip until the liquid stands at the lip. */
export const CARRY_MS = 640;
export const RETURN_MS = 560;
const TIP_AT_MS = CARRY_MS * 0.25;
const UNTIL_UPRIGHT_MS = RETURN_MS * 0.8;
export const MIN_RUN_MS = 700;
export const MAX_RUN_MS = 1500;
/** Longest pour from lift to rest; `EFFECT_WINDOW_MS.pour` is this number. */
export const POUR_MS = CARRY_MS + MAX_RUN_MS + RETURN_MS;

const clamp01 = (t: number): number => Math.max(0, Math.min(1, t));
export const smooth = (t: number): number => { const c = clamp01(t); return c * c * (3 - 2 * c); };

export interface PourPlan {
  /** Which rim it leaves by: 1 is the right one. */
  side: 1 | -1;
  /** The lip, in the source's own drawing. */
  lip: Point;
  /** The source walls rotate about that lip. */
  outline: readonly Point[];
  geometry: Glassware;
  beforeL: number;
  /** Litres that leave. */
  movedL: number;
  runMs: number;
  pulses?: AirAdmission;
  /** Reference stream width at the lip, drawing units. */
  width: number;
  totalMs: number;
  /** Signed tilt at which the liquid stands at the lip, sampled over the run. */
  tilts: number[];
}

const TILT_SAMPLES = 24;

export function pourPlan(geometry: Glassware, beforeL: number, fraction: number, side: 1 | -1, material?: FlowMaterial): PourPlan {
  const outline = outlineOf(geometry);
  const lip: Point = [side === 1 ? 100 - geometry.rimInset : geometry.rimInset, geometry.rimY];
  const movedL = beforeL * clamp01(fraction);
  const top = geometry.sections.at(-1)!;
  const neckMm = top.a === top.b ? top.height * 10 * geometry.heightCm / geometry.fh : 0;
  const { resistance, pulses } = discharge(geometry.mouthMm, neckMm, geometry.iw / top.b, movedL, material);
  const runMs = pourDuration(movedL, geometry.mouthAreaCm2, MIN_RUN_MS, MAX_RUN_MS, resistance);
  const width = Math.min(.97 * top.b, streamWidth(movedL, runMs));
  // A large dose through the smallest neck can occupy the whole bore
  // on a surge. Bound the modulation before integrating it, so neither
  // the falling jet nor the tilt has to clip a parcel after it left.
  if (pulses) {
    const limit = (.97 * top.b / width) ** 2 - 1;
    pulses.strength = Math.min(pulses.strength, Math.max(0, limit));
  }
  const tilts = Array.from({ length: TILT_SAMPLES + 1 }, (_, i) =>
    pouringTilt(geometry, lip, remainingShare(geometry, beforeL, movedL, i / TILT_SAMPLES), side));
  return {
    side,
    lip,
    outline,
    geometry,
    beforeL,
    movedL,
    runMs,
    pulses,
    width,
    totalMs: CARRY_MS + runMs + RETURN_MS,
    tilts,
  };
}

/** Share of the poured liquid that has left the lip. */
export function poured(plan: PourPlan, ms: number): number {
  return released(plan, ms - CARRY_MS);
}

/** 0 at rest on the bench, 1 held over the target. */
export function carried(plan: PourPlan, ms: number): number {
  const back = ms - CARRY_MS - plan.runMs;
  return back <= 0 ? smooth(ms / (CARRY_MS * 0.8)) : 1 - smooth((back - RETURN_MS * 0.12) / (RETURN_MS * 0.88));
}

// At the lip the angle follows the actual remaining litres, even for a trace.
function remainingShare(g: Glassware, before: number, moved: number, pouredShare: number) {
  return clamp01((before - moved * pouredShare) / g.fullAtL);
}

/** Radians, clockwise. */
export function tilt(plan: PourPlan, ms: number): number {
  const back = ms - CARRY_MS - plan.runMs;
  if (back > 0) return plan.tilts[TILT_SAMPLES]! * (1 - smooth(back / UNTIL_UPRIGHT_MS));
  if (ms < CARRY_MS) return plan.tilts[0]! * smooth((ms - TIP_AT_MS) / (CARRY_MS - TIP_AT_MS));
  const at = poured(plan, ms) * TILT_SAMPLES;
  const i = Math.min(TILT_SAMPLES - 1, Math.floor(at));
  // A neck can empty between samples. Refine within their bracket so
  // the falling stream stays attached to the liquid throughout the tip.
  const share = remainingShare(plan.geometry, plan.beforeL, plan.movedL, at / TILT_SAMPLES);
  return pouringTilt(plan.geometry, plan.lip, share, plan.side,
    Math.abs(plan.tilts[i]!), Math.abs(plan.tilts[i + 1]!));
}

export function sourceVolume(plan: PourPlan, ms: number): number {
  return plan.beforeL - plan.movedL * poured(plan, ms);
}

/** Share of the poured liquid that has reached the target. */
export function landed(plan: PourPlan, ms: number, distance: number): number {
  return poured(plan, ms - fallMs(distance));
}

export function resting(plan: PourPlan, ms: number): boolean {
  return ms >= plan.totalMs;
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

/** Intersect the permissible launch positions from the rim to the
 * meniscus. Across each half-unit wall segment the fastest parcel has
 * the most drift at the bottom, while the widest jet is at the top.
 * The offset is measured towards the source from the receiver axis. */
function launchRange(plan: PourPlan, glass: GlassProfile, lipY: number, surfaceY: number) {
  let min = 0, max = Infinity;
  const bottom = Math.max(glass.rimY, Math.min(glass.floorY - 1, surfaceY));
  let y = glass.rimY;
  let radius = (glass.right(y) - glass.left(y)) / 2;
  do {
    const next = Math.min(bottom, y + .5);
    const r = (glass.right(next) - glass.left(next)) / 2;
    const room = Math.min(radius, r) - peakDiameter(plan, y - lipY) / 2 - .5;
    min = Math.max(min, drift(next - lipY) - room);
    max = Math.min(max, drift(y - lipY) + room);
    radius = r;
    y = next;
  } while (y < bottom);
  return { min, max };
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
  const widest = peakDiameter(plan, 0);
  const near = Math.max(0, (mouth - widest) / 2 - 1);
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
  // The launch width alone over-constrains the lip above a narrow
  // mouth and misses drift farther down its neck. Recheck clearance
  // after moving the source, since its shoulder may need more lift.
  for (let i = 0; i < 4; i++) {
    const range = launchRange(plan, glass, hold.y, surfaceY);
    const current = ((glass.rimLeft + glass.rimRight) / 2 - hold.x) * plan.side;
    if (current >= range.min && current <= range.max) break;
    const preferred = drift(surfaceY - hold.y);
    const revised = aim(Math.max(range.min, Math.min(range.max, preferred)));
    hold = { ...revised, y: Math.min(hold.y, revised.y) };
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

/** From the lip (0, 0) downwards in the receiving glass's units. */
export function stream(plan: PourPlan, ms: number, distance: number, contactDip = 0): StreamPoint[] {
  return plan.movedL > 0 ? jetPath(plan, ms - CARRY_MS, distance, plan.side, contactDip) : [];
}
