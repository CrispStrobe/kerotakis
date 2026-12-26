/** State changes for the foam animation. An empty vessel clears the
 * baseline but is not itself a new visual effect. */
import { effectFromEvent, vesselOf, type EngineEvent } from "./magnitudes";

/** Only the increase in outside foam during one engine step can feed a jet.
 * Keep its timing with the head, independently of the shorter gas animation. */
export interface FoamPulse {
  /** Stable across redraws, automatic drainage and manual replays. */
  id?: number;
  /** The previous head was completely removed within the same script. */
  restart?: number;
  /** Standing head in the last displayed scene, retained with a replay. */
  startHeightCm?: number;
  addedLiters: number;
  productionSeconds?: number;
  gasMs?: number;
}

/** Full withdrawals and skimming can empty a head between scene snapshots.
 * Only committed events count. A refusal leaves the baseline intact. */
export function clearedFoam(event: EngineEvent): number[] {
  switch (event.event) {
    case "foam_removed":
    case "discarded":
    case "filtered":
    case "vessel_removed":
      return [vesselOf(event)];
    case "transferred":
      return event.fraction === 1 ? [vesselOf(event)] : [];
    case "spill_created":
      return event.fraction === 1 ? [Number(event.source)] : [];
    case "mixed":
      return [
        ...(event.fraction_a === 1 ? [Number(event.a)] : []),
        ...(event.fraction_b === 1 ? [Number(event.b)] : []),
      ];
    default:
      return [];
  }
}

export function foamPulse(
  before: number, after: number, vessel: number, events: readonly EngineEvent[], operator: unknown,
): FoamPulse {
  const addedLiters = Math.max(0, after - before);
  const op = operator as { op?: string; seconds?: number } | null;
  const seconds = op?.op === "wait" || op?.op === "stir" ? op.seconds : undefined;
  let interval = 0;
  let gasMs: number | undefined;
  // A vent can repeat the production report. Only the latter carries a rate.
  // Concurrent gases share an interval, so do not sum their durations.
  for (const event of events) {
    if (event.event !== "gas_produced" || vesselOf(event) !== vessel) continue;
    const gas = effectFromEvent(event);
    const rate = gas?.gasProduction?.molesPerSecond;
    const duration = rate && rate > 0 ? (gas?.reading ?? 0) / rate : 0;
    if (Number.isFinite(duration) && duration > interval) {
      interval = duration;
      gasMs = gas?.durationMs;
    }
  }
  return {
    addedLiters,
    productionSeconds: seconds && seconds > 0 && Number.isFinite(seconds) ? seconds : interval || undefined,
    gasMs,
  };
}
