import type { SceneVessel } from "./host/EngineHost";

export interface FoamPoint {
  /** Vessel clock, in seconds since the origin of this simulation. */
  seconds: number;
  /** Height of the standing head inside the vessel. */
  heightCm: number;
  /** Excess present now, never the sum of past overflows. */
  outsideMl: number;
  /** Left limit when a command changes the head without advancing the clock. */
  before?: { heightCm: number; outsideMl: number };
}

export interface FoamTrace {
  id: number;
  label: string;
  points: FoamPoint[];
  position?: number;
  truncated?: boolean;
}

const LIMIT = 1000;
type Reading = Pick<SceneVessel, "id" | "label" | "boundary"> & Partial<Pick<SceneVessel, "foam" | "elapsed_s">>;

function point(vessel: Reading): FoamPoint | null {
  const { elapsed_s: seconds, foam } = vessel;
  if (seconds === undefined || !Number.isFinite(seconds) || seconds < 0) return null;
  if (!foam || foam.volume_liters === 0) return { seconds, heightCm: 0, outsideMl: 0 };
  const heightCm = foam.height_cm;
  const outsideMl = vessel.boundary === "open" ? foam.overflow_liters * 1000 : 0;
  if (![foam.volume_liters, heightCm, outsideMl].every(v => Number.isFinite(v) && v >= 0)) return null;
  return { seconds, heightCm, outsideMl };
}

const empty = (p: FoamPoint) => p.heightCm === 0 && p.outsideMl === 0;

/** Vertical jumps belong to the drawing and event history, never to the
 * strictly increasing time axis used to look up an observation. */
export function tracePath(points: readonly FoamPoint[]): FoamPoint[] {
  return points.flatMap(p => p.before ? [{ seconds: p.seconds, ...p.before }, p] : [p]);
}

/** Fold an accepted scene into the current run. Never infer a rise between two
 * commands sharing a clock tick. Undo, deletion or a changed profile starts
 * fresh because an old point may belong to a discarded branch of history. */
export function recordFoam(traces: readonly FoamTrace[], vessels: readonly Reading[], position: number): FoamTrace[] {
  const result: FoamTrace[] = [];
  if (!Number.isSafeInteger(position) || position < 0) return result;
  const previous = new Map(traces.map(t => [t.id, t]));
  for (const vessel of vessels) {
    const { id, label } = vessel;
    const next = point(vessel);
    if (!next) continue;
    const trace = previous.get(id);
    const last = trace?.points.at(-1);
    if (!trace || !last || trace.label !== label || (trace.position ?? 0) > position ||
      last.seconds > next.seconds || (empty(last) && !empty(next))) {
      if (!empty(next)) result.push({ id, label, position, points: [next] });
      continue;
    }
    if (empty(last) && empty(next)) {
      result.push({ ...trace, position });
      continue;
    }
    const replace = last.seconds === next.seconds;
    if (replace && trace.points.length === 1 && empty(next)) continue;
    if (replace && trace.points.length > 1) {
      const { heightCm, outsideMl } = last.before ?? last;
      if (next.heightCm !== heightCm || next.outsideMl !== outsideMl) {
        next.before = { heightCm, outsideMl };
      }
    }
    const dropped = !replace && trace.points.length >= LIMIT;
    const points = trace.points.slice(dropped ? 1 : 0, replace ? -1 : undefined);
    points.push(next);
    result.push({ id, label, position, points, truncated: dropped || trace.truncated });
  }
  return result;
}
