/** The engine's liquid in one vessel, as the moving picture needs it. */
import type { SceneVessel } from "../host/EngineHost";

export type Srgb = readonly [number, number, number];

export interface LiquidLayer { species: string; volumeL: number; srgb: Srgb }

export interface LiquidState {
  volumeL: number;
  cloudiness: number;
  /** Bottom first, as the engine orders them. */
  layers: LiquidLayer[];
}

export const DRY: LiquidState = { volumeL: 0, cloudiness: 0, layers: [] };

export function liquidState(vessel: Pick<SceneVessel, "liquid" | "layers"> | undefined): LiquidState {
  const liquid = vessel?.liquid;
  if (!liquid || !(liquid.volume_l > 0) || !Number.isFinite(liquid.volume_l)) return DRY;
  const layers = vessel.layers?.length
    ? vessel.layers.map((layer) => ({ species: layer.species, volumeL: layer.volume_l, srgb: layer.srgb }))
    : [{ species: "solution", volumeL: liquid.volume_l, srgb: liquid.srgb }];
  return { volumeL: liquid.volume_l, cloudiness: liquid.cloudiness ?? 0, layers };
}

const apart = (a: Srgb, b: Srgb): number => Math.max(...a.map((v, i) => Math.abs(v - b[i]!)));

/** Nothing about the drawn liquid differs. */
export function sameLiquid(a: LiquidState, b: LiquidState): boolean {
  return Math.abs(a.volumeL - b.volumeL) <= 1e-6 + 0.002 * Math.max(a.volumeL, b.volumeL)
    && Math.abs(a.cloudiness - b.cloudiness) < 0.01
    && a.layers.length === b.layers.length
    && a.layers.every((layer, i) => layer.species === b.layers[i]!.species && apart(layer.srgb, b.layers[i]!.srgb) < 3);
}

/**
 * The layer a new one grew out of. The same substance if it was there; else,
 * when the stack kept its shape, whatever stood in that place, because
 * dissolving something renames "water" to "solution" without moving it.
 */
export function cameFrom(layer: LiquidLayer, index: number, to: LiquidState, from: LiquidState): LiquidLayer | undefined {
  const same = from.layers.find((old) => old.species === layer.species);
  if (same) return same;
  const unclaimed = from.layers.filter((old) => !to.layers.some((next) => next.species === old.species));
  if (to.layers.length === from.layers.length) return from.layers[index];
  return unclaimed.length === 1 && to.layers.filter((next) => !from.layers.some((old) => old.species === next.species)).length === 1
    ? unclaimed[0]
    : undefined;
}
