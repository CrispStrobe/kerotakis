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
  const mean = (fn: (r: typeof rows[number]) => number) =>
    training.reduce((sum, r) => sum + fn(r), 0) / training.length;
  const center = mean(r => r.seconds);
  const intercept = mean(r => Math.log(r.ml));
  const slope = mean(r => (r.seconds - center) * (Math.log(r.ml) - intercept)) /
    mean(r => (r.seconds - center) ** 2);
  const halfLifeSeconds = -Math.LN2 / slope;
  if (!(slope < 0 && Number.isFinite(halfLifeSeconds))) return null;
  const holdout = rows.slice(split).map(r => ({
    ...r, predictedMl: Math.exp(intercept + slope * (r.seconds - center)),
  }));
  const rmseMl = Math.sqrt(holdout.reduce((s, r) => s + (r.predictedMl - r.ml) ** 2, 0) / holdout.length);
  return { halfLifeSeconds, training, holdout, rmseMl };
}
