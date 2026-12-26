/**
 * The glass as a pair of walls, for particles rather than for a grid.
 *
 * `glassMask.ts` rasterizes a vessel's `inner` path into cells, which is
 * what a fluid grid wants. A bubble wants to know how far it may go left
 * and right at its own height, on whichever side of the glass it is. Every
 * silhouette in `glassware.ts` is row-convex — one span per height — so the
 * whole question reduces to two numbers per row, and a clamp against them
 * cannot tunnel however hard a growing foam pushes.
 */

import type { Glassware } from "../glassware";
import { pathToPolygon, type Point } from "../glassMask";

/** Rows per user unit. Half a unit is finer than the smallest bubble. */
const ROWS_PER_UNIT = 2;
const ROWS = 140 * ROWS_PER_UNIT + 1;
/** Drawn thickness of the glass between the inner and outer silhouettes. */
export const WALL_THICKNESS = 1.1;

export interface GlassProfile {
  /** y of the open top. */
  rimY: number;
  /** y of the floor the contents rest on. */
  floorY: number;
  /** x of the two rim points. */
  rimLeft: number;
  rimRight: number;
  /** Inner span at a height; clamped to the rim above and the floor below. */
  left(y: number): number;
  right(y: number): number;
  /** Area of the interior between two heights, in square user units. */
  areaBetween(top: number, bottom: number): number;
}

function crossings(polygon: readonly Point[], y: number): number[] {
  const xs: number[] = [];
  for (let a = 0, b = polygon.length - 1; a < polygon.length; b = a++) {
    const [ax, ay] = polygon[a]!;
    const [bx, by] = polygon[b]!;
    if (ay > y !== by > y) xs.push(ax + ((bx - ax) * (y - ay)) / (by - ay));
  }
  return xs;
}

export function glassProfile(geometry: Pick<Glassware, "inner">): GlassProfile {
  const polygon = pathToPolygon(geometry.inner, 12);
  const ys = polygon.map((point) => point[1]);
  const rimY = Math.min(...ys);
  const floorY = Math.max(...ys);
  const lefts = new Float32Array(ROWS);
  const rights = new Float32Array(ROWS);
  for (let row = 0; row < ROWS; row += 1) {
    // Nudged off the vertices: a scanline exactly through one is ambiguous.
    const y = Math.min(floorY - 0.02, Math.max(rimY + 0.02, row / ROWS_PER_UNIT + 1e-3));
    const xs = crossings(polygon, y);
    lefts[row] = xs.length > 0 ? Math.min(...xs) : 50;
    rights[row] = xs.length > 0 ? Math.max(...xs) : 50;
  }
  const sample = (table: Float32Array, y: number): number => {
    const at = Math.min(ROWS - 1.001, Math.max(0, y * ROWS_PER_UNIT));
    const row = Math.floor(at);
    const mix = at - row;
    return table[row]! * (1 - mix) + table[row + 1]! * mix;
  };
  const left = (y: number) => sample(lefts, Math.min(floorY, Math.max(rimY, y)));
  const right = (y: number) => sample(rights, Math.min(floorY, Math.max(rimY, y)));
  return {
    rimY,
    floorY,
    rimLeft: left(rimY),
    rimRight: right(rimY),
    left,
    right,
    areaBetween(top, bottom) {
      const from = Math.max(rimY, Math.min(top, bottom));
      const to = Math.min(floorY, Math.max(top, bottom));
      if (to <= from) return 0;
      const steps = Math.max(1, Math.ceil((to - from) * ROWS_PER_UNIT));
      const h = (to - from) / steps;
      let area = 0;
      for (let i = 0; i < steps; i += 1) {
        const y = from + (i + 0.5) * h;
        area += (right(y) - left(y)) * h;
      }
      return area;
    },
  };
}

const cache = new Map<string, GlassProfile>();

export function profileFor(geometry: Pick<Glassware, "inner">): GlassProfile {
  let profile = cache.get(geometry.inner);
  if (!profile) {
    profile = glassProfile(geometry);
    if (cache.size >= 64) cache.delete(cache.keys().next().value!);
    cache.set(geometry.inner, profile);
  }
  return profile;
}
