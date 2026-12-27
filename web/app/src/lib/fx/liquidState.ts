/** The engine's liquid in one vessel, as the moving picture needs it. */
import type { SceneVessel } from "../host/EngineHost";
import type { FlowMaterial } from "./streamFlow";

export type Srgb = readonly [number, number, number];

export interface LiquidLayer { species: string; volumeL: number; srgb: Srgb }

export interface LiquidState {
  volumeL: number;
  cloudiness: number;
  /** What the cloud is made of, as the light it scatters. */
  cloud: Srgb;
  /** Bottom first, as the engine orders them. */
  layers: LiquidLayer[];
  /** Foam still supported inside the glass. Runoff stays on the bench. */
  head?: { volumeL: number; colour: Srgb };
  material?: FlowMaterial;
}

const WHITE: Srgb = [255, 255, 255];

export const DRY: LiquidState = { volumeL: 0, cloudiness: 0, cloud: WHITE, layers: [] };

/** mol/L of solid at which the engine calls a liquid opaque (`OPAQUE_AT`). */
const OPAQUE_AT = 0.05;

/**
 * The colour of a cloudy liquid. The engine says how opaque it is and lists
 * the solids with their colours; its own turbidity counts every solid that is
 * not a metal, whole until something has settled it, and so does this. What
 * they do not account for is milk, paint or an emulsion, whose colour the
 * engine has already put into the liquid.
 *
 * Grains are seen through the liquid they hang in, so none is brighter than it
 * in any channel: white starch in blue-black starch-iodine is a dark cloud.
 */
export function cloudColour(vessel: Pick<SceneVessel, "liquid" | "layers" | "solids">): Srgb {
  const { liquid } = vessel;
  if (!liquid || !(liquid.cloudiness > 0) || !(liquid.volume_l > 0)) return WHITE;
  const own = (vessel.layers?.length ?? 0) > 1 ? WHITE : liquid.srgb;
  let moles = 0;
  const sum = [0, 0, 0];
  for (const solid of vessel.solids ?? []) {
    if (solid.metallic || solid.represented_by_bulk_object) continue;
    const settled = solid.settled_fraction ?? 1;
    const m = solid.moles * (settled < 1 ? 1 - settled : 1);
    if (!(m > 0)) continue;
    moles += m;
    solid.srgb.forEach((v, k) => { sum[k]! += Math.min(v, own[k]!) * m; });
  }
  const share = Math.min(1, moles / liquid.volume_l / OPAQUE_AT / liquid.cloudiness);
  return [0, 1, 2].map((k) => Math.round((moles > 0 ? (sum[k]! / moles) * share : 0) + own[k]! * (1 - share))) as unknown as Srgb;
}

export function liquidState(vessel: Pick<SceneVessel, "liquid" | "layers" | "solids" | "foam" | "soap_scum"> | undefined): LiquidState {
  const liquid = vessel?.liquid;
  if (!liquid || !(liquid.volume_l > 0) || !Number.isFinite(liquid.volume_l)) return DRY;
  const layers = vessel.layers?.length
    ? vessel.layers.map((layer) => ({ species: layer.species, volumeL: layer.volume_l, srgb: layer.srgb }))
    : [{ species: "solution", volumeL: liquid.volume_l, srgb: liquid.srgb }];
  const foam = vessel.foam;
  const inside = foam ? foam.volume_liters - foam.overflow_liters : 0;
  const head = inside > 0 && layers.length === 1 && !vessel.soap_scum ? { volumeL: inside, colour: foam?.srgb ?? WHITE } : undefined;
  const material = liquid.water_viscosity_cp || liquid.surface_tension_n_m
    ? { viscosityCp: liquid.water_viscosity_cp, tensionNm: liquid.surface_tension_n_m } : undefined;
  return { volumeL: liquid.volume_l, cloudiness: liquid.cloudiness ?? 0, cloud: cloudColour(vessel), layers, head, material };
}

const apart = (a: Srgb, b: Srgb): number => Math.max(...a.map((v, i) => Math.abs(v - b[i]!)));

/** Nothing about the drawn liquid differs. */
export function sameLiquid(a: LiquidState, b: LiquidState): boolean {
  return Math.abs(a.volumeL - b.volumeL) <= 1e-6 + 0.002 * Math.max(a.volumeL, b.volumeL)
    && Math.abs(a.cloudiness - b.cloudiness) < 0.01
    && (Math.min(a.cloudiness, b.cloudiness) < 0.01 || apart(a.cloud, b.cloud) < 3)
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
