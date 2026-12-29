import { compareDecay } from "./foamForecast";
import { knownGlass } from "./glassware";
import type { VideoRecording } from "./foamVideo";

/** Diagnostic only. The operator must mark a post-production interval.
 * Fit log(volume), since log(height) is biased through a shoulder. Reserve
 * the last third chronologically. Never train on a rim-censored reading. */
export function decayEstimate(clip: VideoRecording) {
  const g = knownGlass(clip.vessel);
  const { frames, insideCm, baseY, rimY, offsetS } = clip.ruler;
  if (!g || insideCm !== g.heightCm || frames.length < 6 || baseY <= rimY) return null;
  const volume = (y: number) => g.capacity_ml * g.heightToVolume((baseY - y) / (baseY - rimY));
  const rows: { seconds: number; ml: number; low: number; high: number }[] = [];
  let previous = -Infinity;
  for (const f of frames) {
    const seconds = f.videoSeconds + offsetS;
    if (f.overflow !== false || f.foamY <= rimY + 1 || f.liquidY - f.foamY <= 2 ||
        f.liquidY > baseY || !Number.isFinite(seconds) || seconds <= previous) return null;
    previous = seconds;
    const ml = volume(f.foamY) - volume(f.liquidY);
    // Opposite errors of one pixel at each interface bound the volume
    // change that could be explained by marker placement alone.
    const low = volume(f.foamY + 1) - volume(f.liquidY - 1);
    const high = volume(f.foamY - 1) - volume(f.liquidY + 1);
    if (!(low > 0 && high >= ml && ml >= low)) return null;
    rows.push({ seconds, ml, low, high });
  }
  const split = Math.floor(rows.length * 2 / 3);
  const training = rows.slice(0, split);
  if (training[0]!.low <= training.at(-1)!.high) return null;
  let ceiling = Infinity;
  for (const r of training) {
    if (r.low > ceiling) return null;
    ceiling = Math.min(ceiling, r.high);
  }
  const comparison = compareDecay(frames.map(f => f.videoSeconds), rows.map(r => r.ml), split);
  if (!comparison) return null;
  const { weights, intercept, rate: slope, forecasts, rmse } = comparison;
  let minSlope = 0, maxSlope = 0;
  // The regression slope is linear in log volume. A mark before the
  // mean time has negative weight, so its larger volume gives the faster
  // decay. The extrema are over the original training frames only.
  for (const [i, r] of training.entries()) {
    const weight = weights[i]!;
    const contribution = (ml: number) => weight * (Math.log(ml) - intercept);
    minSlope += contribution(weight < 0 ? r.high : r.low);
    maxSlope += contribution(weight < 0 ? r.low : r.high);
  }
  const halfLifeSeconds = -Math.LN2 / slope;
  if (!(slope < 0 && Number.isFinite(halfLifeSeconds))) return null;
  // A nearly flat admissible line permits arbitrarily slow decay. Keep
  // the missing upper bound explicit in JSON, including at the roundoff limit.
  const upper = -Math.LN2 / maxSlope;
  const markerRange = {
    pixelsPerSurface: 1,
    minSeconds: -Math.LN2 / minSlope,
    maxSeconds: maxSlope < -Number.EPSILON * Math.abs(minSlope) * split && Number.isFinite(upper)
      ? upper : null,
  };
  const holdout = rows.slice(split).map((r, i) => ({
    ...r, predictedMl: forecasts[i]!.exponential, linearMl: forecasts[i]!.linear,
    persistenceMl: forecasts[i]!.persistence,
  }));
  return { halfLifeSeconds, markerRange, training, holdout, rmseMl: rmse.exponential,
    linearRmseMl: rmse.linear, persistenceRmseMl: rmse.persistence };
}
