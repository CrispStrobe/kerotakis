import type { Reading, Recording } from "./foamResiduals";

/** Vertical pixel coordinates refer to the displayed, uncropped video
 * at its intrinsic resolution. A fixed side view is essential. */
export interface FrameMark {
  videoSeconds: number;
  liquidY: number;
  foamY: number;
  overflow?: boolean;
}

export interface VideoScale {
  width: number;
  height: number;
  rimY: number;
  baseY: number;
  insideCm: number;
  /** Vessel time at the beginning of the clip. Negative for pre-roll. */
  offsetS: number;
}

export interface VideoRecording extends Recording {
  ruler: VideoScale & { frames: FrameMark[] };
}

export function measureFrame(scale: VideoScale, frame: FrameMark): Reading | null {
  const { width, height, rimY, baseY, insideCm, offsetS } = scale;
  const { videoSeconds, liquidY, foamY, overflow } = frame;
  if (![width, height, rimY, baseY, foamY, liquidY].every(Number.isSafeInteger) ||
    !(width > 0 && 0 <= rimY && rimY < baseY && baseY <= height &&
      rimY <= foamY && foamY <= liquidY && liquidY <= baseY) ||
    ![insideCm, videoSeconds, offsetS].every(Number.isFinite) || insideCm <= 0 || videoSeconds < 0) return null;
  const seconds = videoSeconds + offsetS;
  if (!(seconds >= 0 && seconds <= 1e9)) return null;
  // Do not infer the volume of a three-dimensional spill from a side view.
  return { seconds, heightCm: (liquidY - foamY) * insideCm / (baseY - rimY), outsideMl: null, overflow };
}

export function videoRecording(vessel: string, source: string, conditions: string,
  scale: VideoScale, frames: readonly FrameMark[]): VideoRecording | null {
  if (!source.trim() || !conditions.trim() || frames.length < 2 || frames.length > 1000) return null;
  const sorted = [...frames].sort((a, b) => a.videoSeconds - b.videoSeconds);
  const points: Reading[] = [];
  for (const mark of sorted) {
    const p = measureFrame(scale, mark);
    if (!p || p.seconds <= (points.at(-1)?.seconds ?? -1)) return null;
    points.push(p);
  }
  return { vessel, source: source.trim(), conditions: conditions.trim(), fps: null, points,
    ruler: { ...scale, frames: sorted } };
}
