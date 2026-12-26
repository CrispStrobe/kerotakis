import type { VapourPlan } from "./fxPlan";
import type { GlassProfile } from "./glassProfile";
import { runoffWalls } from "./foamRunoff";

/** Relative lane across a section, so a rising parcel follows a shoulder
 * into the neck. Both renderers pick the same point at the lip (u = 0).
 * Positive u measures the remaining flight from the rim to dissipation. */
export function vapourPoint(glass: GlassProfile, bench: number, plan: VapourPlan,
  lane: number, seed: number, u: number, sourceY = glass.rimY) {
  const rim = glass.rimY;
  const phase = seed * Math.PI * 2;
  const y = rim - Math.min(0, u) * (sourceY - rim);
  const left = glass.left(y), right = glass.right(y);
  const inside = (left + right) / 2 + lane * .375 * (right - left);
  if (u <= 0) {
    const wave = Math.sin(phase + 7 * u) * Math.sin(Math.PI * u);
    return { x: inside + Math.min(2, (right - left) * .075) * wave, y };
  }
  const length = plan.reach * (.85 + .15 * seed);
  if (!plan.cold) {
    // Warm plumes entrain air as they rise. Stagger the eddies instead
    // of translating an entire bank of identical strokes.
    const roll = Math.sin(phase + u * 9) - Math.sin(phase);
    return { x: inside + lane * u * 8 + roll * (1 + 2.5 * u), y: rim - length * u };
  }
  // Fog displaced over the lip rolls out of the opening BEFORE descending.
  // Its denser core follows the outside wall, including the shoulder.
  const side = lane < 0 ? -1 : 1;
  const walls = runoffWalls(glass);
  const edge = side < 0 ? walls.left : walls.right;
  const radius = 3 + 2 * seed;
  const bend = .29;
  if (u < bend) {
    const f = u / bend;
    const arc = Math.min(13, 3 + .16 * length);
    return { x: inside + (edge(rim, radius) - inside) * f * f * (3 - 2 * f),
      y: rim - 4 * arc * f * (1 - f) };
  }
  const v = (u - bend) / (1 - bend);
  const drop = Math.max(0, bench - rim - radius);
  const distance = length * 2.6 * v * (.56 + .44 * v);
  const fallY = rim + Math.min(drop, distance);
  const spread = Math.min(28, Math.max(0, distance - drop) * .65);
  return { x: edge(fallY, radius) + side * (spread + v * (2 + 2 * Math.sin(phase + 10 * v))), y: fallY };
}

/** A thin SVG filament through the same parcels. Include the exact tangent
 * point so even the shortest track rounds the lip on the outside. */
export function vapourTrace(glass: GlassProfile, bench: number, plan: VapourPlan, lane: number, seed: number) {
  const steps = plan.cold ? 100 : 32;
  const path = [];
  for (let i = 0; i <= steps; i++) {
    const { x, y } = vapourPoint(glass, bench, plan, lane, seed, i / steps);
    path.push((i ? "L" : "M") + x.toFixed(2) + " " + y.toFixed(2));
  }
  return path.join(" ");
}
