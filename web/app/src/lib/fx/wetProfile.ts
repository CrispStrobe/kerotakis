import type { GlassProfile } from "./glassProfile";

/** Drawing units per playback second. Larger bubbles rise faster. */
export function riseSpeed(radius: number): number {
  return 9 + 27 * Math.sqrt(radius);
}

/** Inside edges shared by all cross-sections over a vertical interval.
 * GlassProfile interpolates between half-unit rows. Include both ends as
 * well as each row so a narrow shoulder between stops cannot be crossed. */
export function corridor(glass: GlassProfile, top: number, bottom: number) {
  let left = Math.max(glass.left(top), glass.left(bottom));
  let right = Math.min(glass.right(top), glass.right(bottom));
  for (let y = Math.ceil(2 * top) / 2; y < bottom; y += .5) {
    left = Math.max(left, glass.left(y));
    right = Math.min(right, glass.right(y));
  }
  return { left, right };
}

/** Furthest x of a line segment plus a disc. start and end are y offsets
 * from the disc centre within [-radius, radius]. The furthest contact is
 * along the segment normal, or at an endpoint when that lies off the line. */
export function discContact(x: number, slope: number, start: number, end: number, radius: number): number {
  const normal = radius * slope / Math.sqrt(1 + slope * slope);
  const dy = Math.min(end, Math.max(start, normal));
  return x + (dy - start) * slope + Math.sqrt(Math.max(0, radius * radius - dy * dy));
}

/** Constrain a whole disc, including a shoulder or rounded floor its
 * centre hasn't reached. Stretch y for an ellipse. */
function atLevel(
  glass: GlassProfile, x: number, y: number, radius: number, verticalRadius = radius,
) {
  let left = glass.left(y) + radius;
  let right = glass.right(y) - radius;
  // The profile is linear between the half-unit scanlines. Straight
  // sections need only the centre and the endpoints on adjacent slopes.
  const stretch = radius / verticalRadius;
  const top = y - verticalRadius;
  const bottom = y + verticalRadius;
  let a = top, l = glass.left(a), r = glass.right(a);
  for (let row = Math.floor(top * 2) + 1; a < bottom; row++) {
    const b = Math.min(bottom, row / 2);
    const nextL = glass.left(b), nextR = glass.right(b);
    const start = (a - y) * stretch, end = (b - y) * stretch;
    if (l !== nextL) left = Math.max(left, discContact(l, (nextL - l) / (end - start), start, end, radius));
    if (r !== nextR) right = Math.min(right, -discContact(-r, (r - nextR) / (end - start), start, end, radius));
    a = b;
    l = nextL;
    r = nextR;
  }
  // A bubble larger than the neck deforms. Reducing the radius by half
  // the overlap clears each side by at least that much at every height.
  if (left > right) return { x: (left + right) / 2, radius: Math.max(0, radius - (left - right) / 2) };
  return { x: Math.max(left, Math.min(right, x)), radius };
}

/** Centre line for a fixed-size particle. */
export function fitDisc(glass: GlassProfile, x: number, y: number, radius: number, verticalRadius = radius): number {
  return atLevel(glass, x, y, radius, verticalRadius).x;
}

/** Fit a deformable particle between two horizontal boundaries before
 * testing the walls at its new height. */
export function immersedDisc(glass: GlassProfile, x: number, y: number, radius: number, top: number, bed: number) {
  const r = Math.max(0, Math.min(radius, (bed - top) / 2));
  const level = Math.max(top + r, Math.min(bed - r, y));
  const fit = atLevel(glass, x, level, r);
  return { x: fit.x, y: level, radius: fit.radius };
}
