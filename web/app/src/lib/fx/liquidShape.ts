/**
 * The shape a given amount of liquid takes in a tilted glass.
 *
 * Liquid does not turn with the glass that holds it: its surface stays level
 * and the glass turns round it. So a tilted vessel is its silhouette cut by a
 * level line, placed where the same AREA is left below it as the engine's
 * volume fills when the glass stands upright. The angle a pour needs then
 * follows from what is still in the vessel, rather than being an animation
 * constant: a full beaker spills at a nod, a nearly empty one has to be
 * turned almost on its side.
 */

import { pathToPolygon, type Point } from "../glassMask";
import { fillHeight, type Glassware } from "../glassware";
import type { GlassProfile } from "./glassProfile";

export type { Point };

/** World "down" in the frame of a glass turned clockwise by `tilt` radians. */
export function downIn(tilt: number): Point {
  return [Math.sin(tilt), Math.cos(tilt)];
}

export function polygonArea(polygon: readonly Point[]): number {
  let twice = 0;
  for (let a = 0, b = polygon.length - 1; a < polygon.length; b = a++) {
    twice += polygon[b]![0] * polygon[a]![1] - polygon[a]![0] * polygon[b]![1];
  }
  return Math.abs(twice) / 2;
}

/** The part of a polygon at least `depth` along `down`. */
export function below(polygon: readonly Point[], down: Point, depth: number): Point[] {
  const out: Point[] = [];
  const at = (p: Point) => p[0] * down[0] + p[1] * down[1] - depth;
  for (let a = 0, b = polygon.length - 1; a < polygon.length; b = a++) {
    const [from, to] = [polygon[b]!, polygon[a]!];
    const [df, dt] = [at(from), at(to)];
    if (df >= 0 !== dt >= 0) {
      const t = df / (df - dt);
      out.push([from[0] + (to[0] - from[0]) * t, from[1] + (to[1] - from[1]) * t]);
    }
    if (dt >= 0) out.push(to);
  }
  return out;
}

/** Depth along `down` of the level surface that keeps `area` below it. */
export function surfaceDepth(polygon: readonly Point[], down: Point, area: number): number {
  let lo = Infinity;
  let hi = -Infinity;
  for (const [x, y] of polygon) {
    const d = x * down[0] + y * down[1];
    lo = Math.min(lo, d);
    hi = Math.max(hi, d);
  }
  for (let i = 0; i < 22; i += 1) {
    const mid = (lo + hi) / 2;
    if (polygonArea(below(polygon, down, mid)) > area) lo = mid;
    else hi = mid;
  }
  return (lo + hi) / 2;
}

/** Where the surface meets the two walls, left end first. */
export function surfaceEnds(polygon: readonly Point[], down: Point, depth: number): [Point, Point] | null {
  const hits: Point[] = [];
  const at = (p: Point) => p[0] * down[0] + p[1] * down[1] - depth;
  for (let a = 0, b = polygon.length - 1; a < polygon.length; b = a++) {
    const [from, to] = [polygon[b]!, polygon[a]!];
    const [df, dt] = [at(from), at(to)];
    if (df >= 0 === dt >= 0) continue;
    const t = df / (df - dt);
    hits.push([from[0] + (to[0] - from[0]) * t, from[1] + (to[1] - from[1]) * t]);
  }
  if (hits.length < 2) return null;
  const along = (p: Point) => p[0] * down[1] - p[1] * down[0];
  hits.sort((a, b) => along(a) - along(b));
  return [hits[0]!, hits[hits.length - 1]!];
}

/** Past this a hand would be holding the glass upside down. */
export const MAX_TILT = (118 * Math.PI) / 180;

/**
 * How far a glass must turn before `area` of liquid stands at its lip, in
 * radians, signed by the side it pours over. Anything more runs out.
 */
export function pouringTilt(polygon: readonly Point[], lip: Point, area: number, side: 1 | -1): number {
  let lo = 0;
  let hi = MAX_TILT;
  for (let i = 0; i < 20; i += 1) {
    const mid = (lo + hi) / 2;
    const down = downIn(mid * side);
    const held = polygonArea(below(polygon, down, lip[0] * down[0] + lip[1] * down[1]));
    if (held > area) lo = mid;
    else hi = mid;
  }
  return ((lo + hi) / 2) * side;
}

const outlines = new Map<string, Point[]>();
export function outlineOf(geometry: Pick<Glassware, "inner">): Point[] {
  let outline = outlines.get(geometry.inner);
  if (!outline) {
    outline = pathToPolygon(geometry.inner, 8);
    outlines.set(geometry.inner, outline);
  }
  return outline;
}

/**
 * Drawn height part of the way from one volume to another. The still picture
 * gives any liquid at least a few units so that a trace can be seen; that
 * allowance is carried across here, so a moving level starts and ends exactly
 * where the still one stands instead of jumping by it.
 */
export function shownHeight(geometry: Glassware, fromL: number, toL: number, share: number): number {
  const lift = (liters: number) => fillHeight(geometry, liters) - fillHeight(geometry, liters, 0);
  const liters = fromL + (toL - fromL) * share;
  return fillHeight(geometry, liters, 0) + lift(fromL) + (lift(toL) - lift(fromL)) * share;
}

/** The upright area under that height; both pictures agree on it. */
export function areaAtHeight(geometry: Glassware, glass: GlassProfile, height: number): number {
  return height > 0 ? glass.areaBetween(geometry.by - height, geometry.by) : 0;
}
