import type { Glassware } from "../glassware";
import type { GlassProfile } from "./glassProfile";
import type { FoamTarget } from "./foamSim";

/** A fraction of the incoming *volume* occupies a different fraction of
 * the projected *area* and of the *height*. Equal height intervals resolve
 * even a long neck that accounts for only a few percent of the capacity. */
export interface FoamFront {
  volume: number[];
  area: number[];
  /** Excess per unit of internal foam, with playback limits only. */
  spillRatio: number;
}

const SLICES = 48;
const MIN_FULL_RISE = 1.5;
const MAX_RISE = 3;

export function foamFront(
  g: Glassware, glass: GlassProfile, surface: number, top: number,
  volumeLiters: number, overflowLiters: number,
): FoamFront | undefined {
  if (surface <= top || g.fh <= 0) return undefined;
  const bottomVolume = g.heightToVolume((g.by - surface) / g.fh);
  const volume = [0], area = [0];
  let prev = surface;
  for (let i = 1; i <= SLICES; i++) {
    const y = surface - (surface - top) * i / SLICES;
    volume.push(g.heightToVolume((g.by - y) / g.fh) - bottomVolume);
    area.push(area[i - 1]! + glass.areaBetween(y, prev));
    prev = y;
  }
  if (!(area[SLICES]! > 0 && volume[SLICES]! > 0)) return undefined;
  // If the inventory gives no positive remainder despite a visible head,
  // fall back to the volume of that head so the front can still pass it.
  const inside = volumeLiters > overflowLiters ? volumeLiters - overflowLiters : g.fullAtL * volume[SLICES]!;
  for (const series of [area, volume]) {
    const end = series[SLICES]!;
    for (let i = 1; i <= SLICES; i++) series[i] = series[i]! / end;
  }
  // The head and the spill are projected at different scales. Using their
  // drawn area ratio made equal doses reach the rim at different times in
  // vessels of equal capacity. Use the actual inventory for the rise.
  // Limit only the playback pace: show a full glass filling over at least
  // 1.5 time constants even in a flood, and let a trickle cross by three.
  // A nearly full glass has less room left, so its rise can still be brief.
  const excess = Math.min(overflowLiters, g.fullAtL / Math.expm1(MIN_FULL_RISE));
  const spillRatio = inside > 0 && excess > 0 ? Math.max(1 / Math.expm1(MAX_RISE), excess / inside) : 0;
  return { volume, area, spillRatio };
}

/** Translate a share on a monotone scale to the same level on another.
 * An omitted scale denotes height, the uniform sampling coordinate. */
export function frontShare(share: number, from?: number[], to?: number[]): number {
  if (share <= 0 || share >= 1) return Math.max(0, Math.min(1, share));
  let lo = 0, hi = SLICES;
  if (from) {
    while (hi > lo + 1) {
      const mid = (lo + hi) >>> 1;
      if (from[mid]! <= share) lo = mid;
      else hi = mid;
    }
  } else {
    lo = Math.floor(share * SLICES);
    hi = lo + 1;
  }
  const u = from ? (share - from[lo]!) / (from[hi]! - from[lo]!) : share * SLICES - lo;
  return to ? to[lo]! + u * (to[hi]! - to[lo]!) : (lo + u) / SLICES;
}

/** Advance in volume coordinates until the rim, then spend the remaining
 * drawn area outside. Translate back each tick so a changing waterline or
 * a second dose starts at the currently drawn area. */
export function advanceFront(current: number, target: FoamTarget, follow: number): number {
  const { insideArea, spillArea, fill } = target;
  const total = insideArea + spillArea;
  if (!fill || current >= insideArea) return current + (total - current) * follow;
  const v = frontShare(current / insideArea, fill.area, fill.volume);
  const next = v + (1 + fill.spillRatio - v) * follow;
  // A tick can straddle the rim. Carry just the fraction of the excess
  // that arrived in this tick into the exterior drawing scale.
  if (next > 1 && fill.spillRatio > 0) return insideArea + spillArea * ((next - 1) / fill.spillRatio);
  return insideArea * frontShare(next, fill.volume, fill.area);
}

/** Sample the same first-order arrival for the SVG clipping edge. Once the
 * area reaches the lip, overflow can start. Stop at three time constants
 * for heads that approach their final level asymptotically. */
export function frontTiming(target: FoamTarget, startHeight: number) {
  const { insideArea, spillArea, riseSeconds, fill } = target;
  const start = Math.min(1, Math.max(0, startHeight));
  const initial = fill ? frontShare(start, undefined, fill.volume) : start;
  if (insideArea <= 0 || initial >= 1) return { seconds: 0, easing: "linear" };
  const ratio = fill?.spillRatio ?? spillArea / insideArea;
  const time = ratio > 0 ? Math.min(MAX_RISE, Math.log1p((1 - initial) / ratio)) : MAX_RISE;
  const stops = Array.from({ length: SLICES + 1 }, (_, i) => {
    const arrived = Math.expm1(-time * i / SLICES) / Math.expm1(-time);
    const volume = initial + (1 - initial) * arrived;
    const h = fill ? frontShare(volume, fill.volume) : volume;
    return ((h - start) / (1 - start)).toFixed(4);
  });
  return { seconds: riseSeconds * time, easing: `linear(${stops.join(",")})` };
}
