import type { SceneLayer, SceneVessel } from "./host/EngineHost";

export interface EmulsionPlayback {
  oil: SceneLayer;
  hostSpecies: string;
  beforeL: number;
  afterL: number;
  elapsedSeconds: number;
  hostAfterL: number;
  oilAfterL: number;
  beforeCloudiness: number;
}

/** Match the two adjacent phases only where the scene closes the volume balance. */
export function emulsionPlayback(before: SceneVessel, after: SceneVessel, material: string): EmulsionPlayback | undefined {
  const beforeHost = before.layers?.[0];
  const afterHost = after.layers?.[0];
  const beforeOil = before.layers?.[1]?.name === material ? before.layers[1] : undefined;
  const afterOil = after.layers?.[1]?.name === material ? after.layers[1] : undefined;
  const oil = afterOil ?? beforeOil;
  if (!oil || !beforeHost || !afterHost || beforeHost.species !== afterHost.species) return;
  const beforeL = before.emulsion?.material === material ? before.emulsion.dispersed_volume_l : 0;
  const afterL = after.emulsion?.material === material ? after.emulsion.dispersed_volume_l : 0;
  const difference = afterL - beforeL;
  const beforeOilL = beforeOil?.volume_l ?? 0;
  const oilAfterL = afterOil?.volume_l ?? 0;
  const sameVolume = (a: number, b: number) => Math.abs(a - b) <= 1e-8;
  if (sameVolume(beforeL, afterL) || !sameVolume(beforeOilL, oilAfterL + difference)
    || !sameVolume(beforeHost.volume_l + difference, afterHost.volume_l)
    || !sameVolume(before.liquid?.volume_l ?? 0, after.liquid?.volume_l ?? 0)) return;
  return {
    oil, hostSpecies: afterHost.species, beforeL, afterL,
    elapsedSeconds: Math.max(0, after.elapsed_s - before.elapsed_s),
    hostAfterL: afterHost.volume_l, oilAfterL,
    beforeCloudiness: before.liquid?.cloudiness ?? 0,
  };
}

/** Reproduce the modeled decay over a compressed render window. */
export function emulsionProgress(progress: number, playback: EmulsionPlayback, halfLife: number): number {
  if (playback.afterL >= playback.beforeL || !(halfLife > 0) || !(playback.elapsedSeconds > 0)) return progress;
  const exponent = -Math.LN2 * playback.elapsedSeconds / halfLife;
  return Math.expm1(exponent * progress) / Math.expm1(exponent);
}
