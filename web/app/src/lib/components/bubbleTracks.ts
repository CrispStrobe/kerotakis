import type { GlassProfile } from "../fx/glassProfile";
import { corridor } from "../fx/wetProfile";
import { scatter } from "./vesselHelpers";

/** Each segment of the SVG trajectory moves through its own band of
 * liquid. Adjacent segments share an endpoint in the overlap of their
 * bands. This lets a broad train in the body converge into the neck. */
export function bubbleTracks(glass: GlassProfile, surfaceY: number, bedY: number, strength: number, count: number) {
  const surface = Math.max(glass.rimY, surfaceY);
  const bed = Math.min(glass.floorY, bedY);
  const fill = bed - surface;
  if (!(fill >= 1)) return [];
  return Array.from({ length: count }, (_, i) => {
    const radius = Math.min(fill * .2, (.82 + 1.3 * strength) * (.46 + .65 * scatter(i, 2)));
    const margin = radius + .18; // include the film stroke
    const y = bed - margin - radius * .65;
    const rise = y - surface - margin;
    const bands = Array.from({ length: 4 }, (_, j) =>
      corridor(glass, y - rise * (j + 1) / 4 - margin, y - rise * j / 4 + margin));
    const lane = .05 + .9 * scatter(i);
    const sway = Math.min(.55 + 2.5 * strength, rise * .1) * (i % 2 ? -1 : 1);
    const path = [0, 1, 0, -1, 0].map((drift, j) => {
      const lower = bands[Math.max(0, j - 1)]!;
      const upper = bands[Math.min(3, j)]!;
      const left = Math.max(lower.left, upper.left) + margin;
      const right = Math.min(lower.right, upper.right) - margin;
      return Math.max(left, Math.min(right, left + lane * (right - left) + drift * sway));
    });
    const x = path[4]!;
    // The still picture (including reduced motion) is on the same path.
    const phase = scatter(i, 1);
    const rest = .18 + .65 * phase;
    const j = Math.floor(rest * 4);
    const restX = path[j]! + (path[j + 1]! - path[j]!) * (rest * 4 - j);
    const motion = `--rise:${rise}px;--rest:${-rise * rest}px;--rest-x:${restX - x}px`
      + path.slice(0, 4).map((v, k) => `;--x${k}:${v - x}px`).join("");
    return { x, y, radius, rise, path, phase, motion };
  });
}

/** A surface pop is centred on its emerging bubble. Leave space for the
 * expanding ripple and the whole drop flight below the rim. */
export function surfacePop(glass: GlassProfile, surface: number, x: number, radius: number, strength: number, i: number) {
  const spread = radius * (2.1 + strength * 2.2);
  const halfHeight = spread * 1.28 * .21 + .6;
  const band = corridor(glass, surface - halfHeight, surface + halfHeight);
  const reach = Math.min(band.right - x, x - band.left);
  const ripple = Math.min(Math.max(0, reach - .6) / 1.28, spread);
  const drop = radius * .34;
  const margin = drop + .26;
  const height = Math.min(surface - glass.rimY - margin, (2 + 11 * strength) * (.32 + .68 * scatter(i, 3)));
  if (!(height > 1)) return { ripple, drop, height: 0, drift: 0 };
  const { left, right } = corridor(glass, surface - height - margin, surface + margin);
  if (x < left + margin || x > right - margin) return { ripple, drop, height: 0, drift: 0 };
  const drift = Math.sign(50 - x) * Math.min(strength * (3 + 8 * scatter(i, 4)), Math.abs(50 - x));
  return { ripple, drop, height, drift };
}
