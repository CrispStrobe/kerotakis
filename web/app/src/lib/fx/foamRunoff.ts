import { WALL_THICKNESS, type GlassProfile } from "./glassProfile";
import { discContact } from "./wetProfile";

/** Exterior contact lines for a stream of half-width r or a disc of radius r.
 * The outermost edge also sets the space to leave for a puddle on each side. */
export interface RunoffWalls {
  left(y: number, radius?: number): number;
  right(y: number, radius?: number): number;
  minX: number;
  maxX: number;
}

const cache = new WeakMap<GlassProfile, RunoffWalls>();
const STEP = 0.5; // same resolution as the glass profile
const MAX_RADIUS = 5;
/** How far a stream can follow a wall inwards per unit of descent. */
export const FOOT_TAPER = .5;

/** Follow sloping walls, but let a stream detach where the foot curves
 * sharply back under the glass. The shallow taper of a dish stays wet. */
function side(glass: GlassProfile, sign: -1 | 1) {
  const edge = sign < 0 ? glass.left : glass.right;
  const last = Math.ceil((glass.floorY - glass.rimY) / STEP);
  const wall = new Float32Array(last + 1);
  let outermost = -Infinity;
  for (let i = 0; i <= last; i++) {
    const x = sign * edge(glass.rimY + i * STEP) + WALL_THICKNESS;
    wall[i] = i && x < wall[i - 1]! - STEP * FOOT_TAPER ? wall[i - 1]! : x;
    outermost = Math.max(outermost, wall[i]!);
  }

  // Dilate the wall by a disc. Adding r horizontally at the centre cuts
  // through a sloping shoulder. On each segment the furthest contact is
  // along its normal, clamped to its ends. Tabulate once per glass so the
  // constraint passes need only interpolate.
  const bounds = [wall];
  for (let k = 1; k <= MAX_RADIUS / STEP; k++) {
    const row = new Float32Array(last + 1);
    const radius = k * STEP;
    for (let i = 0; i <= last; i++) {
      let x = wall[i]! + radius;
      const end = Math.min(last, i + k);
      for (let j = Math.max(0, i - k); j < end; j++) {
        const slope = (wall[j + 1]! - wall[j]!) / STEP;
        if (slope === 0) continue;
        const start = (j - i) * STEP;
        x = Math.max(x, discContact(wall[j]!, slope, start, start + STEP, radius));
      }
      row[i] = x;
    }
    bounds.push(row);
  }

  function contact(y: number, radius = 0): number {
    const at = Math.max(0, Math.min(last, (y - glass.rimY) / STEP));
    const i = Math.min(last - 1, Math.floor(at));
    const r = Math.min(MAX_RADIUS, radius) / STEP;
    const k = Math.min(bounds.length - 2, Math.floor(r));
    const a = bounds[k]!, b = bounds[k + 1]!;
    const low = a[i]! + (a[i + 1]! - a[i]!) * (at - i);
    const high = b[i]! + (b[i + 1]! - b[i]!) * (at - i);
    return sign * (low + (high - low) * (r - k) + Math.max(0, radius - MAX_RADIUS));
  }
  return { contact, extent: sign * outermost };
}

export function runoffWalls(glass: GlassProfile): RunoffWalls {
  let result = cache.get(glass);
  if (!result) {
    const left = side(glass, -1), right = side(glass, 1);
    result = { left: left.contact, right: right.contact, minX: left.extent, maxX: right.extent };
    cache.set(glass, result);
  }
  return result;
}

/** Playback model. As films drain and cells merge, a smaller fraction of
 * the projected area can cling to a wall. The engine already removed the
 * lost volume. Only redistribute the surviving area here. */
export function drainedShare(age: number) {
  return 1 - 2 ** -Math.max(0, Math.min(1, age));
}

export function filmMobility(age: number) {
  const drained = drainedShare(age);
  return {
    contact: 1 - .8 * drained,
    spread: 1 + .6 * drained,
  };
}
