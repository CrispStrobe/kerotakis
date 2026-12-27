import type { Point } from "../glassMask";
import type { Glassware } from "../glassware";

/** Cross section through a circular vessel. In the thin-wall limit an
 * orthographic ray at normalised radius b meets a rear stripe at azimuth
 * 2 asin(b/n) − asin(b). A stripe near the fold has two visible images.
 * This is a lighting approximation using water as the reference medium.
 * No optical property is inferred for an unknown mixture. */
export const FILM_INDEX = 1.333;
const WATER = FILM_INDEX;

export function filmThicknessNm(age: number): number {
  const drained = Number.isFinite(age) ? Math.min(1, Math.max(0, age)) : 0;
  return 480 / (1 + 3 * drained);
}
export const rearAngle = (b: number) => 2 * Math.asin(b / WATER) - Math.asin(b);
const fold = Math.sqrt((4 - WATER * WATER) / 3);

function imageRadius(angle: number, outer: boolean): number {
  let lo = outer ? 1 : 0, hi = fold;
  for (let i = 0; i < 32; i++) {
    const mid = (lo + hi) / 2;
    if (rearAngle(mid) < angle) lo = mid;
    else hi = mid;
  }
  return (lo + hi) / 2;
}

// Two edges of the same narrow window reflected in the rear wall.
const edges = [.312, .347] as const;
const inner = edges.map(a => imageRadius(a, false));
const outer = edges.map(a => imageRadius(a, true));

interface LightBand {
  points: Point[];
  path: string;
}

interface GlassLight {
  window: LightBand;
  inner: LightBand;
  outer: LightBand;
}

const cache = new WeakMap<Glassware, GlassLight>();

/** Sample at every change of slope, including short heels and shoulders.
 * SVG and Canvas use identical vertices, even when the liquid tilts. */
export function glassLight(g: Glassware): GlassLight {
  const cached = cache.get(g);
  if (cached) return cached;
  const stations: Point[] = [[g.sections[0]!.a / 2, g.by]];
  for (const s of g.sections) stations.push([s.b / 2, g.by - s.base - s.height]);
  const strip = (a: number, b: number): LightBand => {
    const edge = (u: number) => stations.map(([r, y]): Point => [50 + u * r, y]);
    const points = [...edge(a), ...edge(b).reverse()];
    const path = "M " + points.map(([x, y]) => x.toFixed(3) + " " + y.toFixed(3)).join(" L ") + " Z";
    return { points, path };
  };
  const light = {
    // Surface normal bisects view and the two edges of the light source.
    window: strip(-Math.sin(.86), -Math.sin(.70)),
    inner: strip(inner[0]!, inner[1]!),
    outer: strip(outer[0]!, outer[1]!),
  };
  cache.set(g, light);
  return light;
}

/** Two-beam reflection at a soap film, at the rim of a visible cell.
 * Only a faint highlight takes this colour, leaving the measured dye
 * below it. The assumed film thickness is illustrative. */
export function filmColour(age: number, upper: boolean): string {
  const thickness = filmThicknessNm(age) * (upper ? .84 : 1.16);
  const path = 2 * WATER * thickness * Math.sqrt(1 - (.88 / WATER) ** 2);
  const channels = [650, 530, 460].map(nm => Math.round(224 - 31 * Math.cos(2 * Math.PI * path / nm)));
  return "rgb(" + channels.join(" ") + ")";
}
