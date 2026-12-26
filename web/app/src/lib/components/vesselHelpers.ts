import type { SceneVessel } from "../host/EngineHost";
import { headHeight, layerHeight, type Glassware } from "../glassware";
import type { Effect } from "../magnitudes";
import { profileFor } from "../fx/glassProfile";
import type { Rgb } from "../fx/fxPlan";

export type InstrumentReadout = {
  effect: Effect;
  kind: string;
  glyph: string;
  digits: number;
  unit: string;
  value: number | undefined;
};

export type LiveInstrumentReadout = InstrumentReadout & { value: number };

export function selectNewestInstrumentReadout(
  candidates: (InstrumentReadout | undefined)[],
): LiveInstrumentReadout | undefined {
  let newest: LiveInstrumentReadout | undefined;
  for (const candidate of candidates) {
    if (!candidate || candidate.value === undefined) continue;
    const live: LiveInstrumentReadout = { ...candidate, value: candidate.value };
    if (!newest || live.effect.at >= newest.effect.at) newest = live;
  }
  return newest;
}

export function surfaceParticleX(
  innerX: number,
  innerW: number,
  index: number,
  count: number,
  cleared: number,
): number {
  const gap = Math.max(0, Math.min(0.94, cleared));
  if (gap < 0.001) return innerX + ((index + 0.5) / count) * innerW;
  const right = index % 2 === 1;
  const rank = Math.floor(index / 2);
  const perSide = Math.ceil(count / 2);
  const bandWidth = (innerW * (1 - gap)) / 2;
  const offset = ((rank + 0.5) / perSide) * bandWidth;
  return right ? innerX + innerW - offset : innerX + offset;
}

export function surfaceColourX(index: number, count: number, spread: number): number {
  const centreOffset = (index - (count - 1) / 2) * 3.2;
  const direction = index % 2 === 0 ? -1 : 1;
  return 50 + centreOffset + direction * Math.max(0, Math.min(1, spread)) * (22 + (index % 3) * 4);
}

export function computeFoamHeight(
  geom: Glassware,
  liquidH: number,
  liquidVolume: number,
  foam: SceneVessel["foam"],
): number {
  return foam ? headHeight(geom, geom.by - liquidH, liquidVolume, foam.volume_liters, foam.overflow_liters > 0) : 0;
}

/**
 * A stable per-cell fraction in [0,1), from the cell's index alone.
 *
 * GUI-128. Low-discrepancy irrational multipliers per axis (starting with the
 * R2 plastic-number sequence) so successive bubbles fill a rectangle without
 * falling onto a lattice or diagonal band, and remain deterministic for SSR.
 */
const SCATTER_AXES = [
  0.7548776662466927, 0.5698402909980532, 0.6180339887498949, 0.3247179572447460,
  0.8191725133961644, 0.4301597090019467, 0.2451223338516541, 0.9061372198963032,
];

export function scatter(i: number, axis = 0): number {
  const x = (i + 1) * SCATTER_AXES[axis % SCATTER_AXES.length]!;
  return x - Math.floor(x);
}

export type StackedLiquidLayer = {
  species: string;
  name: string;
  volume_l: number;
  srgb: [number, number, number];
  colour_word: string;
  y: number;
  h: number;
};

export function computeStackedLayers(
  liquid: SceneVessel["liquid"],
  layers: SceneVessel["layers"],
  liquidH: number,
  bottomY: number,
  fallbackName: string,
  geometry?: Glassware,
): StackedLiquidLayer[] {
  if (!liquid || liquidH <= 0) return [];
  const source =
    layers && layers.length > 0
      ? layers
      : [
          {
            species: "solution",
            name: fallbackName,
            volume_l: liquid.volume_l,
            srgb: liquid.srgb,
            colour_word: liquid.colour_word,
          },
        ];
  const total = source.reduce((s, l) => s + l.volume_l, 0) || 1;
  let bottom = bottomY;
  let held = 0;
  return source.map((l) => {
    held += l.volume_l / total;
    const y = bottomY - (geometry ? layerHeight(geometry, liquidH, held) : held * liquidH);
    const h = bottom - y;
    bottom = y;
    return { ...l, y: bottom, h };
  });
}

export type EmulsionLayerAnimation = {
  oil: {
    species: string;
    name: string;
    srgb: [number, number, number];
    colour_word: string;
  };
  oilAfterL: number;
  beforeL: number;
  afterL: number;
  progress: number;
};

export function computePaintedLayers(
  stackedLayers: StackedLiquidLayer[],
  emulsionAnimation: EmulsionLayerAnimation | null,
): StackedLiquidLayer[] {
  const host = stackedLayers[0];
  if (!emulsionAnimation || !host) return stackedLayers;
  const { oil, oilAfterL, beforeL, afterL, progress } = emulsionAnimation;
  const pixelsPerL = host.h / host.volume_l;
  const offset = (afterL - beforeL) * pixelsPerL * (1 - progress);
  const oilLayer = stackedLayers.find((layer) => layer.species === oil.species);
  const others = stackedLayers.slice(oilLayer ? 2 : 1);
  return [
    { ...host, y: host.y + offset, h: Math.max(0, host.h - offset) },
    { ...oil, volume_l: oilAfterL, y: oilLayer?.y ?? host.y, h: Math.max(0, (oilLayer?.h ?? 0) + offset) },
    ...others,
  ];
}

export const rgb = (c: [number, number, number]): string => `rgb(${c[0]},${c[1]},${c[2]})`;

/**
 * The engine's srgb is TRANSMITTED light: pure water transmits white,
 * and painting that as an opaque white block is the wrong physics on
 * screen. Opacity follows how much the liquid tints — colourless water
 * reads as glassy, saturated permanganate as nearly solid colour.
 */
export function liquidOpacity(c: [number, number, number]): number {
  const tint = 1 - Math.min(c[0], c[1], c[2]) / 255;
  return 0.16 + 0.78 * tint;
}

export const unitRgb = (c: readonly [number, number, number]): Rgb => [
  c[0] / 255,
  c[1] / 255,
  c[2] / 255,
];

export function wavelengthFromUnit(unit?: string): number | null {
  const value = unit?.match(/([\d.]+)\s*nm/i)?.[1];
  return value ? Number(value) : null;
}

export function wavelengthColour(wavelength: number | null): string {
  if (wavelength === null) return "var(--instrument)";
  const clamped = Math.min(740, Math.max(380, wavelength));
  return `hsl(${270 - ((clamped - 380) / 360) * 270} 88% 54%)`;
}

/** Highlights run down the drawn wall, so a flask's follow its shoulders. */
export function buildSheenPaths(geom: Glassware, bottomY: number): { left: string; right: string } {
  const glass = profileFor(geom);
  const run = (from: number, to: number, x: (y: number) => number): string =>
    Array.from({ length: 15 }, (_, i) => from + ((to - from) * i) / 14)
      .map((y, i) => `${i === 0 ? "M" : "L"} ${x(y).toFixed(2)} ${y.toFixed(2)}`)
      .join(" ");
  const top = glass.rimY;
  return {
    left: run(top + 5, bottomY - 8, (y) => glass.left(y) + 3.5),
    right: run(top + 10, bottomY - 14, (y) => glass.right(y) - 4),
  };
}

/** The mouth of the glass, as the ring it is. */
export function buildRim(geom: Glassware): { cx: number; y: number; rx: number; ry: number } {
  const glass = profileFor(geom);
  const rx = (glass.rimRight - glass.rimLeft) / 2 + 1;
  return {
    cx: (glass.rimLeft + glass.rimRight) / 2,
    y: glass.rimY,
    rx,
    ry: Math.min(2.4, rx * 0.12 + 0.6),
  };
}

/** A layer's surface between the walls at its own height. */
export function buildSurfaceLip(geom: Glassware, y: number, h: number): { lens: string; near: string } {
  const glass = profileFor(geom);
  const [l, r] = [glass.left(y + 0.5), glass.right(y + 0.5)];
  const dip = Math.min(2.6, h * 0.45, (r - l) * 0.09);
  const near = `M ${l} ${y} Q ${(l + r) / 2} ${y + dip * 2} ${r} ${y}`;
  return { near, lens: `${near} Q ${(l + r) / 2} ${y - dip * 1.2} ${l} ${y} Z` };
}

/** A ribbon first rolls out over the lip and then wets the outer wall.
 * Sample every shoulder so the centreline cannot cut across the flask. */
export function runoffPath(g: Glassware, side: number, fall: number, width: number, lift: number) {
  const glass = profileFor(g);
  const lip = side < 0 ? glass.rimLeft : glass.rimRight;
  const wall = side < 0 ? glass.left : glass.right;
  const rim = glass.rimY;
  const samples = Math.ceil(fall / 3);
  const offset = width * 0.46 + 0.8;
  const arc = Math.max(2, Math.min(7, width * 0.6));
  const path = [`M${lip - side * width * 0.46} ${rim}`,
    `C${lip - side * width * 0.46} ${rim - arc - lift}
     ${lip + side * offset} ${rim - arc - lift} ${lip + side * offset} ${rim}`];
  // Hold the last broad span around a rounded foot.
  let edge = lip;
  for (let i = 1; i <= samples; i++) {
    const y = rim + fall * i / samples;
    const x = wall(Math.min(y, glass.floorY - 5));
    if (y < glass.floorY - 8 || side * (x - edge) > 0) edge = x;
    path.push(`L${(edge + side * offset).toFixed(2)} ${y.toFixed(2)}`);
  }
  return { curve: path.join(" "), endX: edge + side * offset };
}
