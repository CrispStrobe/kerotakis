import type { Glassware } from "../glassware";
import { profileFor } from "./glassProfile";
import { filmMobility, FOOT_TAPER, runoffWalls } from "./foamRunoff";
import { foamLift, type FoamTarget } from "./foamSim";
import { FULL_SPILL_AREA } from "./fxPlan";

/**
 * Spend the same projected area as the live layer on a pair of rivulets.
 * A long sloping wall consumes more foam than the same vertical drop.
 * Only the unused share can collect on the bench.
 */
function rivulet(g: Glassware, side: number, benchY: number, area: number, width: number, spread: number) {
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
  // A quarter ellipse with area π·2r·h/4. Once lateral room runs
  // out, let the pile grow upwards instead of silently losing area.
  // Shear away from the foot only when there is a slope to clear.
  const poolX = wall(benchY);
  const outer = side < 0 ? walls.minX : walls.maxX;
  const offset = Math.abs(poolX - outer);
  const shear = offset > 0 ? FOOT_TAPER : 0;
  const span = Math.min(44, 84 - Math.abs(outer - 50));
  const poolWidth = Math.min(span / 2, Math.sqrt(poolArea * spread / (Math.PI * .29)));
  let poolHeight = poolWidth > 0 ? 2 * poolArea / (Math.PI * poolWidth) : 0;
  // The maximum horizontal projection of a sheared quarter ellipse.
  const bounded = Math.hypot(2 * poolWidth, shear * poolHeight) + Math.abs(poolX - 50) > 84;
  const poolTransform = `matrix(${side} 0 ${bounded ? 0 : -side * shear} 1 ${poolX} ${benchY})`;
  let poolPath = `M0 0 V${-poolHeight} A${2 * poolWidth} ${poolHeight} 0 0 1 ${2 * poolWidth} 0 Z`;
  if (bounded) {
    // Stop shifting slices once they clear the widest point. Both edges
    // have the same shift, preserving the area of each trapezoid.
    const n = 32;
    const angle = Math.PI / (2 * n);
    poolHeight *= angle / Math.sin(angle);
    const inner = [], outerEdge = [];
    for (let i = 0; i <= n; i++) {
      const y = poolHeight * Math.sin(i * angle);
      const x = Math.min(offset, shear * y);
      inner.push(`${x} ${-y}`);
      outerEdge.push(`${x + 2 * poolWidth * Math.cos(i * angle)} ${-y}`);
    }
    poolPath = "M" + inner.concat(outerEdge.reverse()).join(" L") + " Z";
  }
  return { side, curve: path.join(" "), endX: x, endY: y, poolWidth, poolHeight, poolArea, poolX, poolPath, poolTransform, bounded, distance,
    travelSeconds: .12 + .097 * Math.sqrt(distance) };
}

export function foamCascade(g: Glassware, target: FoamTarget, benchY: number) {
  const { spillArea, exitSpeed = 0, pulseArea = 0 } = target;
  const scale = spillArea / FULL_SPILL_AREA;
  const bore = 2 * (50 - g.rimInset);
  const lift = foamLift(exitSpeed, pulseArea, bore);
  const film = filmMobility(target.age);
  const widthFor = (area: number) => 1.4 + 6.6 * film.contact * Math.sqrt(area / FULL_SPILL_AREA);
  const width = widthFor(spillArea);
  const previous = Math.max(0, spillArea - pulseArea);
  // A small fixed imbalance breaks mirror symmetry without changing the
  // total or rerolling the path every time the engine reports drainage.
  const streams = [-1, 1].map(side => {
    const share = .5 - side * .04;
    const flow = rivulet(g, side, benchY, spillArea * share, width, film.spread);
    // Keep an old trickle visible while a wider new film overtakes it.
    // A previous dose can have reached the bench on just one side.
    const standing = previous > 0 && pulseArea > 0
      ? rivulet(g, side, benchY, previous * share, widthFor(previous), film.spread) : null;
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
