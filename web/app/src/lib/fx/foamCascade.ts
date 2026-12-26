import type { Glassware } from "../glassware";
import { profileFor } from "./glassProfile";
import { FOOT_TAPER, runoffWalls } from "./foamRunoff";
import { foamLift, type FoamTarget } from "./foamSim";
import { FULL_SPILL_AREA } from "./fxPlan";

/**
 * Spend the same projected area as the live layer on a pair of rivulets.
 * A long sloping wall consumes more foam than the same vertical drop.
 * Only the unused share can collect on the bench.
 */
function rivulet(g: Glassware, side: number, benchY: number, area: number, width: number) {
  const glass = profileFor(g);
  const walls = runoffWalls(glass);
  const lip = side < 0 ? glass.rimLeft : glass.rimRight;
  const wall = side < 0 ? walls.left : walls.right;
  const rim = glass.rimY;
  const radius = width / 2;
  const start = lip - side * radius;
  // The transient jet sits above the lip. Letting its lift lengthen the
  // wall path used to move the puddle when the jet animation expired.
  const arc = width * .62;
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
  // A quarter ellipse of width 2r and height .58r. Keep its origin at
  // the glass/bench contact, independent of the width of the incoming
  // stream. Shear away from the foot by the wall's steepest inward taper.
  const poolWidth = Math.min(22, Math.sqrt(poolArea / (Math.PI * .29)));
  const poolX = wall(benchY);
  const poolHeight = .58 * poolWidth;
  const poolTransform = `matrix(${side} 0 ${-side * FOOT_TAPER} 1 ${poolX} ${benchY})`;
  const poolPath = `M0 0 V${-poolHeight} A${2 * poolWidth} ${poolHeight} 0 0 1 ${2 * poolWidth} 0 Z`;
  return { side, curve: path.join(" "), endX: x, endY: y, poolWidth, poolArea, poolX, poolPath, poolTransform, distance,
    travelSeconds: .12 + .097 * Math.sqrt(distance) };
}

export function foamCascade(g: Glassware, target: FoamTarget, benchY: number) {
  const { spillArea, exitSpeed = 0, pulseArea = 0 } = target;
  const scale = spillArea / FULL_SPILL_AREA;
  const bore = 2 * (50 - g.rimInset);
  const lift = foamLift(exitSpeed, pulseArea, bore);
  const widthFor = (area: number) => 1.4 + 6.6 * Math.sqrt(area / FULL_SPILL_AREA);
  const width = widthFor(spillArea);
  const previous = Math.max(0, spillArea - pulseArea);
  // A small fixed imbalance breaks mirror symmetry without changing the
  // total or rerolling the path every time the engine reports drainage.
  const streams = [-1, 1].map(side => {
    const share = .5 - side * .04;
    const flow = rivulet(g, side, benchY, spillArea * share, width);
    // Keep an old trickle visible while a wider new film overtakes it.
    // A previous dose can have reached the bench on just one side.
    const standing = previous > 0 && pulseArea > 0
      ? rivulet(g, side, benchY, previous * share, widthFor(previous)) : null;
    const initialScale = flow.poolWidth > 0 && standing ? standing.poolWidth / flow.poolWidth : 0;
    return { ...flow, standing, initialScale, previousWidth: widthFor(previous) };
  });
  const continuing = pulseArea < spillArea;
  return { width, bore, lift, streams, scale, continuing, pulseArea,
    reachesBench: streams.some(stream => stream.endY >= benchY),
    // A faster column takes longer to lose its upward momentum. Fold
    // the cap back into the streams after this single surge.
    surgeSeconds: .44 + Math.sqrt(lift) * .19 };
}
