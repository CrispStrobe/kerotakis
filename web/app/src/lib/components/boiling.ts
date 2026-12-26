import type { GlassProfile } from "../fx/glassProfile";
import { scatter } from "./vesselHelpers";

/** Place the boiling surface and the SVG bubbles in the same bore as the live particles. */
export function boilingLayout(glass: GlassProfile, depth: number, strength: number) {
  const surface = glass.floorY - depth;
  const halfWidth = (y: number) => (glass.right(y) - glass.left(y)) / 2;
  // Leave room for the line and its vertical motion, including at a full rim.
  const amplitude = Math.min(1 + 1.5 * strength, depth * .18, halfWidth(surface) * .16);
  const y = Math.max(surface, glass.rimY + amplitude + 1);
  const reach = Math.min(halfWidth(y - amplitude - 1), halfWidth(y + amplitude + 1)) - .6;
  const wave = `M ${50 - reach} ${y} Q ${50 - reach / 2} ${y - 2 * amplitude} 50 ${y}`
    + ` Q ${50 + reach / 2} ${y + 2 * amplitude} ${50 + reach} ${y}`;

  const bubbles = Array.from({ length: Math.round(4 + 14 * strength) }, (_, i) => {
    const r = Math.min(depth * .2, (1.3 + strength * 2.1) * (.6 + .54 * scatter(i, 2)));
    const margin = r + .35;
    const bottom = glass.floorY - margin - r * .65;
    const rise = bottom - surface - margin;
    // The width at the start and end alone can miss a flask's shoulder.
    // Fit the whole straight trajectory, leaving room for the bubble's edge
    // both above and below its centre, including in a rounded tube.
    const room = (at: number) => Math.min(halfWidth(at - margin), halfWidth(at + margin)) - margin;
    const start = room(bottom);
    const drift = room(bottom - rise) - start;
    let scale = 1;
    for (let d = .5; d < rise; d += .5) {
      scale = Math.min(scale, room(bottom - d) / (start + drift * d / rise));
    }
    const lane = (2 * scatter(i) - 1) * scale;
    return { x: 50 + lane * start, y: bottom, r, drift: lane * drift, rise, phase: scatter(i, 1) };
  });
  return { wave, bubbles };
}
