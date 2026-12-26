import type { Glassware } from "../glassware";
import { profileFor } from "./glassProfile";
import { runoffWalls } from "./foamRunoff";
import { foamLift, type FoamTarget } from "./foamSim";
import { FULL_SPILL_AREA } from "./fxPlan";

/**
 * Spend the same projected area as the live layer on a pair of rivulets.
 * A long sloping wall consumes more foam than the same vertical drop.
 * Only the unused share can collect on the bench.
 */
function rivulet(g: Glassware, side: number, benchY: number, area: number, width: number, arc: number) {
  const glass = profileFor(g);
  const walls = runoffWalls(glass);
  const lip = side < 0 ? glass.rimLeft : glass.rimRight;
  const wall = side < 0 ? walls.left : walls.right;
  const rim = glass.rimY;
  const radius = width / 2;
  const start = lip - side * radius;
  let x = wall(rim, radius), y = rim;
  const path = [`M${start} ${rim} C${start} ${rim - arc} ${x} ${rim - arc} ${x} ${rim}`];
  // Allow for the bend over the glass. The minimum visible cap stays
  // attached at the mouth even for a trace smaller than this bend.
  let distance = Math.abs(x - start) + arc;
  const available = area / width;
  while (y < benchY && distance < available) {
    const nextY = Math.min(benchY, y + 2);
    const nextX = wall(nextY, radius);
    const segment = Math.hypot(nextX - x, nextY - y);
    const part = Math.min(1, (available - distance) / segment);
    x += (nextX - x) * part;
    y += (nextY - y) * part;
    distance += segment * part;
    path.push(`L${x.toFixed(2)} ${y.toFixed(2)}`);
    if (part < 1) break;
  }
  const poolArea = y >= benchY ? Math.max(0, area - width * distance) : 0;
  // Project a shallow mound outwards from the contact point.
  const poolWidth = Math.min(22, Math.sqrt(poolArea / (Math.PI * .29)));
  return { side, curve: path.join(" "), endX: x, endY: y, poolWidth, poolArea, distance,
    travelSeconds: .12 + .097 * Math.sqrt(distance) };
}

export function foamCascade(g: Glassware, target: FoamTarget, benchY: number) {
  const { spillArea, exitSpeed = 0, pulseArea = 0 } = target;
  const scale = spillArea / FULL_SPILL_AREA;
  const bore = 2 * (50 - g.rimInset);
  const lift = foamLift(exitSpeed, pulseArea, bore);
  const width = 1.4 + 6.6 * Math.sqrt(scale);
  // A small fixed imbalance breaks mirror symmetry without changing the
  // total or rerolling the path every time the engine reports drainage.
  const streams = [-1, 1].map(side => rivulet(g, side, benchY,
    spillArea * (.5 - side * .04), width, width * .62 + Math.min(4, lift * .16)));
  const continuing = pulseArea < spillArea;
  return { width, bore, lift, streams, scale, continuing, pulseArea,
    reachesBench: streams.some(stream => stream.endY >= benchY),
    // A faster column takes longer to lose its upward momentum. Fold
    // the cap back into the streams after this single surge.
    surgeSeconds: .44 + Math.sqrt(lift) * .19 };
}
