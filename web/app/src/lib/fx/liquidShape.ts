/**
 * The shape a given amount of liquid takes in a tilted glass.
 *
 * The horizontal liquid plane cuts a circular segment from every section
 * of the vessel. Those segments determine how much is left. The silhouette
 * gives the visible outline of the result, once the level is known.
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

// Positive nodes and weights of the eight-point Gauss–Legendre rule.
const NODES = [.1834346424956498, .525532409916329, .7966664774136267, .9602898564975363];
const WEIGHTS = [.362683783378362, .3137066458778873, .2223810344533745, .1012285362903763];

/** Fraction of the vessel below a level plane. The fill has the same
 * circular cross sections as glassware.heightToVolume. A single scale
 * factor converts the drawing's volume to the capacity at the rim. */
export function tiltedShare(g: Glassware, down: Point, depth: number): number {
  const horizontal = Math.abs(down[0]);
  const vertical = down[1];
  if (horizontal < 1e-10) {
    const fill = g.heightToVolume((g.by - depth / vertical) / g.fh);
    return vertical > 0 ? fill : 1 - fill;
  }
  let volume = 0;
  for (const { a, b, base, height, start, end } of g.sections) {
    // At either end, c is the horizontal offset of the cut from the
    // axis. Material from c to the positive rim is under the surface.
    const c0 = (depth - 50 * down[0] - (g.by - base) * vertical) / horizontal;
    const c1 = c0 + height * vertical / horizontal;
    const r0 = a / 2, r1 = b / 2;
    if (c0 >= r0 && c1 >= r1) continue;
    if (c0 <= -r0 && c1 <= -r1) { volume += end - start; continue; }

    // Split exactly where the cut enters and leaves the bore. Integrate
    // the full remainder analytically, including for nearly upright glass
    // where the partially wet band can be arbitrarily thin.
    const crossing = (lo: number, hi: number) => lo / (lo - hi);
    const left = c0 > r0 ? crossing(c0 - r0, c1 - r1)
      : c0 < -r0 ? crossing(c0 + r0, c1 + r1) : 0;
    const right = c1 > r1 ? crossing(c0 - r0, c1 - r1)
      : c1 < -r1 ? crossing(c0 + r0, c1 + r1) : 1;
    const radius = (u: number) => r0 + u * (r1 - r0);
    const whole = (u: number, v: number) => {
      const r = radius(u), s = radius(v);
      return 4 * (v - u) * height * (r * r + r * s + s * s);
    };
    if (c0 < -r0) volume += whole(0, left);
    if (c1 < -r1) volume += whole(right, 1);

    // Integrate circular segments over the remaining part of this
    // frustum. The upright table omits the common factor π/12.
    const segment = (u: number) => {
      const r = radius(u);
      if (r <= 0) return 0;
      const x = Math.max(-1, Math.min(1, (c0 + u * (c1 - c0)) / r));
      return r * r * (Math.acos(x) - x * Math.sqrt(1 - x * x));
    };
    const middle = (left + right) / 2, half = (right - left) / 2;
    for (let i = 0; i < NODES.length; i++) {
      const du = half * NODES[i]!;
      volume += half * height * (12 / Math.PI) * WEIGHTS[i]! * (segment(middle - du) + segment(middle + du));
    }
  }
  return volume / g.sections.at(-1)!.end;
}

/** Position the surface or a layer interface by the volume under it. */
export function liquidDepth(g: Glassware, down: Point, share: number): number {
  let lo = Infinity, hi = -Infinity;
  for (const [x, y] of outlineOf(g)) {
    const d = x * down[0] + y * down[1];
    lo = Math.min(lo, d);
    hi = Math.max(hi, d);
  }
  if (share <= 0) return hi;
  if (share >= 1) return lo;
  for (let i = 0; i < 22; i++) {
    const mid = (lo + hi) / 2;
    if (tiltedShare(g, down, mid) > share) lo = mid;
    else hi = mid;
  }
  return (lo + hi) / 2;
}

/** At the dry angle every point on the pouring side is uphill from
 * the lip. The steepest line from the lip to a linear wall touches a
 * section endpoint. A short neck over broad shoulders needs extra turn. */
export function emptyAngle(g: Glassware): number {
  const radius = 50 - g.rimInset;
  let slope = 0;
  for (const section of g.sections) {
    const depth = g.by - section.base - g.rimY;
    slope = Math.max(slope, (section.a / 2 - radius) / depth);
  }
  return Math.PI / 2 + Math.atan(slope);
}

/** Tilt just far enough for the remaining volume to touch the lip. */
export function pouringTilt(g: Glassware, lip: Point, share: number, side: 1 | -1, lo = 0, hi = emptyAngle(g)): number {
  while (hi - lo > 1e-6) {
    const mid = (lo + hi) / 2;
    const down = downIn(mid * side);
    const held = tiltedShare(g, down, lip[0] * down[0] + lip[1] * down[1]);
    if (held > share) lo = mid;
    else hi = mid;
  }
  return ((lo + hi) / 2) * side;
}

const outlines = new Map<string, Point[]>();
export function outlineOf(geometry: Pick<Glassware, "inner">): Point[] {
  let outline = outlines.get(geometry.inner);
  if (!outline) {
    outline = pathToPolygon(geometry.inner, 8);
    if (outlines.size >= 64) outlines.delete(outlines.keys().next().value!);
    outlines.set(geometry.inner, outline);
  }
  return outline;
}

/**
 * Drawn height part of the way from one volume to another. The still picture
 * gives any liquid at least a few units so that a trace can be seen; that
 * allowance is carried across here, so a moving level starts and ends exactly
 * where the still one stands instead of jumping by it. Fade that allowance
 * while lifting the glass so only the real volume reaches the lip.
 */
export function shownHeight(geometry: Glassware, fromL: number, toL: number, share: number, magnify = 1): number {
  const lift = (liters: number) => fillHeight(geometry, liters) - fillHeight(geometry, liters, 0);
  const liters = fromL + (toL - fromL) * share;
  return fillHeight(geometry, liters, 0) + magnify * ((1 - share) * lift(fromL) + share * lift(toL));
}

/** The upright area under that height; both pictures agree on it. */
export function areaAtHeight(geometry: Glassware, glass: GlassProfile, height: number): number {
  return height > 0 ? glass.areaBetween(geometry.by - height, geometry.by) : 0;
}
