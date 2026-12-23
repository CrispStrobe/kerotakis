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
  if (back > 0) return plan.tilts[TILT_SAMPLES]! * (1 - smooth(back / (RETURN_MS * 0.8)));
  if (ms < CARRY_MS) return plan.tilts[0]! * smooth((ms - CARRY_MS * 0.25) / (CARRY_MS * 0.75));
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
