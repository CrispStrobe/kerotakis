/**
 * What the moving picture is told to draw, and which engine number told it.
 *
 * This is the whole contract between the bench and the animated layer. The
 * vessel component has already read the engine's scene and events and turned
 * them into the magnitudes in `magnitudes.ts`; a plan turns those into areas,
 * rates and heights in the drawing's own units. Everything here is pure, so
 * the rule the bench lives by can be tested without a GPU: more gas, more
 * foam or more vapour must give a visibly larger picture, and nothing may
 * appear that no number asked for.
 */

import { resistance } from "../foamBalance";
import { headHeight, type Glassware } from "../glassware";
import { foamSpillScale } from "../magnitudes";
import { foamFront } from "./foamFront";
import type { FoamTarget } from "./foamSim";
import type { GlassProfile } from "./glassProfile";

export type Rgb = readonly [number, number, number];

export interface GasSource {
  kind: "fizz" | "boil" | "ferment" | "electrode";
  /** Bubbles leaving their sites per second of screen time. */
  perSecond: number;
  /** Typical radius on arrival, viewBox units. */
  radius: number;
  /** How many nucleation sites the trains rise from. */
  sites: number;
  /** x of the electrode the gas belongs to, when it belongs to one. */
  at?: number;
}

export interface VapourPlan {
  perSecond: number;
  /** How far above the mouth it climbs before it is gone, viewBox units. */
  reach: number;
  opacity: number;
  /** Heavier than air: it pours over the rim instead of rising. */
  cold: boolean;
}

export interface GrainFall {
  /** The effect's own timestamp: each fall is released once. */
  at: number;
  count: number;
  radius: number;
  colour: Rgb;
  dissolving: boolean;
}

export interface FlamePlan {
  baseY: number;
  height: number;
  halfWidth: number;
  /** Separate tongues: a hotter fire is a wider one, not only a taller one. */
  tongues: number;
  colour: Rgb;
  seed: number;
}

export interface FxPlan {
  surfaceY: number;
  floorY: number;
  /** Top of the settled deposit; where falling solid comes to rest. */
  depositY: number;
  liquidColour: Rgb;
  foam: (FoamTarget & { tint: Rgb }) | null;
  gas: GasSource[];
  /** A closed outlet also stops parcels emitted before the boundary changed. */
  covered?: boolean;
  vapour: VapourPlan | null;
  grains: GrainFall[];
  flame: FlamePlan | null;
  burst: { at: number; magnitude: number } | null;
}

/** Outside area at the top of `foamSpillScale`, square user units. */
export const FULL_SPILL_AREA = 3400;

/** One bubble in the SVG fallback stands for this many in the live layer. */
const BUBBLES_PER_MARK = 14;

export interface FoamInput {
  volumeLiters: number;
  overflowLiters: number;
  /** New excess in this step. Standalone plans default to one fresh pour. */
  addedLiters?: number;
  srgb: readonly [number, number, number];
  liquidLiters: number;
  /** Engine half-life, when a foam event named one. */
  halfLifeSeconds?: number;
  /** Bench seconds since this head was first seen. */
  ageSeconds: number;
  /** Modelled lifetime of the gas feeding it, milliseconds. */
  gasMs?: number;
  /** Integration interval of the production event, before UI time scaling. */
  productionSeconds?: number;
  covered?: boolean;
}

/**
 * The head and the spill, as areas. While foam fits, its height is the same
 * `fillHeight` the liquid and the SVG head use, so both layers agree. Once
 * the engine reports overflow the head is at the rim by definition — foam
 * cannot leave a glass it has not filled — and the excess is measured by
 * the same log window the SVG spill uses.
 */
export function foamTarget(
  foam: FoamInput,
  geometry: Glassware,
  glass: GlassProfile,
  surfaceY: number,
): FoamTarget | null {
  if (!(foam.volumeLiters > 0)) return null;
  const overflow = foam.covered ? 0 : Math.max(0, foam.overflowLiters);
  const spill = foamSpillScale(overflow, geometry.fullAtL);
  const topY = surfaceY - headHeight(geometry, surfaceY, foam.liquidLiters, foam.volumeLiters, overflow > 0);
  const riseSeconds = Math.max(0.55, Math.min(2.4, (foam.gasMs ?? 3000) / 4000));
  // Continuity, Q/A. Spread an excess over its production interval, at
  // least the playback rise time for an impulse. The foam solver spends
  // only *new* excess. This is a bounded visual cue, not a velocity reading.
  const interval = Math.max(riseSeconds, foam.productionSeconds ?? 0);
  const added = Math.min(overflow, Math.max(0, foam.addedLiters ?? overflow));
  const previous = foamSpillScale(overflow - added, geometry.fullAtL);
  const flow = 1000 * added / interval; // mL/s = cm³/s
  // Compress the resistance index to a bounded playback correction.
  // Never spend the inventory a second time to represent a longer neck.
  // Q/A already accounts for the mouth. Refer the extra path resistance
  // to a cylinder of that bore before converting flow to a bounded speed.
  const areaRatio = geometry.mouthAreaCm2 * geometry.heightCm / geometry.capacity_ml;
  const drag = (resistance(geometry)-1) * areaRatio**2;
  const effectiveFlow = flow / Math.sqrt(1+drag);
  const exitSpeed = 135 * Math.tanh(effectiveFlow / (160 * geometry.mouthAreaCm2));
  const halfLife = foam.halfLifeSeconds ?? 180;
  return {
    surfaceY,
    insideArea: glass.areaBetween(topY, surfaceY),
    fill: foamFront(geometry, glass, surfaceY, topY, foam.volumeLiters, overflow),
    spillArea: spill * FULL_SPILL_AREA,
    pulseArea: (spill - previous) * FULL_SPILL_AREA,
    riseSeconds, exitSpeed,
    age: Math.max(0, Math.min(1, foam.ageSeconds / Math.max(1, halfLife))),
  };
}

/**
 * Fizz, boil and ferment. `period` is the engine-derived seconds per visible
 * bubble that the SVG marks already use, so a source twice as fast makes
 * twice the bubbles here as well.
 */
export function gasSource(
  kind: GasSource["kind"],
  magnitude: number,
  periodSeconds: number,
  at?: number,
): GasSource {
  const m = Math.max(0, Math.min(1, magnitude));
  const marks = kind === "boil" ? 4 + 14 * m : 3 + 11 * m;
  const period = Math.max(0.25, periodSeconds);
  return {
    kind,
    perSecond: Math.min(260, (marks / period) * (kind === "boil" ? 3.2 : kind === "ferment" ? 2 : BUBBLES_PER_MARK)),
    radius: kind === "boil" ? 1.5 + 2.6 * m : kind === "electrode" ? 0.6 + 0.4 * m : 0.75 + 0.85 * m,
    sites: Math.round((kind === "boil" ? 5 : 9) + 26 * m),
    ...(at === undefined ? {} : { at }),
  };
}

export function vapourPlan(magnitude: number, cold: boolean, mouthAreaCm2 = 6): VapourPlan {
  const m = Math.max(0, Math.min(1, magnitude));
  return {
    perSecond: 7 + 23 * m,
    // A narrower bore concentrates the same release. Bound this visual
    // scaling to the stage and keep the number of parcels independent.
    reach: (24 + 32 * m) * (.8 + .4 / (1 + Math.max(0, mouthAreaCm2) / 6)),
    opacity: 0.42 + 0.40 * m,
    cold,
  };
}

/** Deposit particles are the engine's moles; a flake is a share of one. */
export function grainFall(
  at: number,
  particles: { count: number; radiusScale: number },
  colour: Rgb,
  dissolving: boolean,
): GrainFall {
  return {
    at,
    count: particles.count * (dissolving ? 12 : 34),
    radius: Math.max(0.42, Math.min(1.25, 0.62 * particles.radiusScale)),
    colour,
    dissolving,
  };
}

/**
 * `magnitude` is the released energy's log window. The flame stands on what
 * is burning, or in the mouth of a vessel too narrow to let it burn inside.
 */
export function flamePlan(
  magnitude: number,
  colour: Rgb,
  seed: number,
  glass: GlassProfile,
  contentsY: number,
): FlamePlan {
  const m = Math.max(0, Math.min(1, magnitude));
  const mouth = (glass.rimRight - glass.rimLeft) / 2;
  const surface = Math.min(contentsY, glass.floorY - 1);
  const within = (glass.right(surface) - glass.left(surface)) / 2;
  const necked = within > mouth * 1.3;
  const room = necked ? mouth : Math.min(mouth, within);
  const height = 30 + 52 * m;
  return {
    baseY: necked ? glass.rimY + 3 : surface + 1,
    height,
    halfWidth: Math.max(8, Math.min(height * 0.5, room * 0.96)),
    tongues: room > 16 ? 1 + Math.round(2 + 2 * m) : 1,
    colour,
    seed,
  };
}

/** `#rgb`, `#rrggbb` or `rgb(r, g, b)` → 0-1 channels. */
export function parseColour(css: string | undefined, fallback: Rgb): Rgb {
  if (!css) return fallback;
  const hex = /^#([0-9a-f]{3}|[0-9a-f]{6})$/i.exec(css.trim())?.[1];
  if (hex) {
    const wide = hex.length === 3 ? [...hex].map((c) => c + c).join("") : hex;
    return [0, 2, 4].map((i) => parseInt(wide.slice(i, i + 2), 16) / 255) as unknown as Rgb;
  }
  const parts = css.match(/^rgba?\(([^)]+)\)$/i)?.[1]?.split(/[\s,/]+/).map(Number);
  if (parts && parts.length >= 3 && parts.slice(0, 3).every(Number.isFinite)) {
    return [parts[0]! / 255, parts[1]! / 255, parts[2]! / 255];
  }
  return fallback;
}
