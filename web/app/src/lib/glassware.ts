import { parseProfile, profileSpec } from "./vesselProfile";
import dimensions from "../../../glassware.json";
import type { SceneSolid } from "./host/EngineHost";

/**
 * Per-kind glassware geometry inside the 100×140 viewBox Vessel.svelte draws.
 *
 * `inner` is the fill silhouette — liquids and deposits are clipped to it, so
 * a conical flask holds its liquid in a cone. `glass` is the stroked outline.
 * `by` is the floor contents rest on: it MUST be the lowest point of `inner`,
 * or a correctly sized layer leaves an unpainted strip between the deposit and
 * the drawn bottom of the vessel. `glasswareFloorsMatchTheirSilhouettes` in
 * glassware.test.ts holds that invariant.
 *
 * `fh` is the height a `fullAtL`-litre fill draws at, measured up from `by`.
 */
export type Glassware = {
  /** Left edge of the fill rect. */
  ix: number;
  /** Width of the fill rect. */
  iw: number;
  /** Floor: the y contents sit on. */
  by: number;
  /** Opening, including the inside edge where overflow first crosses the rim. */
  rimY: number;
  rimInset: number;
  /** Height of a full fill. */
  fh: number;
  /** Volume, in litres, that draws as a full fill. */
  fullAtL: number;
  /** Real capacity of this kind, in millilitres. */
  capacity_ml: number;
  heightCm: number;
  mouthAreaCm2: number;
  mouthMm: number;
  /** Circular frusta in drawing units for both upright and tilted fills.
   * a and b are the diameters at the lower and upper ends. */
  sections: readonly { a: number; b: number; base: number; height: number; start: number; end: number }[];
  /**
   * Maps a volume fraction (0–1 of capacity) to a fill-height fraction (0–1
   * of fh). Integrated over the varying width of the vessel. The inverse
   * is `heightToVolume`.
   */
  volumeToHeight: (vFrac: number) => number;
  /** Inverse of volumeToHeight: height fraction → volume fraction. */
  heightToVolume: (hFrac: number) => number;
  glass: string;
  inner: string;
  svgW: number;
};

/** The dimensions used in the core foam observable and the bench. Each row
 * is [y, bore] in drawing units from floor to lip. The integral of D² dy
 * gives volume up to one constant, fixed by the volume at the rim. */
export function glassware(spec: (typeof dimensions)[keyof typeof dimensions], svgW = 150, foot = ""): Glassware {
  const { profile, capacity_ml, height_cm } = spec;
  const by = profile[0]![0]!;
  const rimY = profile.at(-1)![0]!;
  const mouth = profile.at(-1)![1]!;
  const fh = by - rimY;
  const iw = Math.max(...profile.map(point => point[1]!));
  // Volume of a circular frustum, omitting the common factor π/12.
  const weight = (a: number, b: number) => a * a + a * b + b * b;
  let volume = 0;
  const sections = profile.slice(1).map((point, index) => {
    const bottom = profile[index]!;
    const a = bottom[1]!, b = point[1]!;
    const base = by - bottom[0]!, height = bottom[0]! - point[0]!;
    const start = volume;
    volume += height * weight(a, b);
    return { a, b, base, height, start, end: volume };
  });
  const volumeToHeight = (fraction: number) => {
    if (fraction <= 0 || fraction >= 1) return Math.max(0, Math.min(1, fraction));
    const v = fraction * volume;
    const { a, b, base, height, start, end } = sections.find(s => s.end >= v)!;
    const x = (v - start) / (end - start);
    // Interpolate diameter cubed, then recover height from the partial
    // volume. This form stays well conditioned even for a straight wall.
    const d = Math.cbrt((1 - x) * a ** 3 + x * b ** 3);
    return (base + height * x * weight(a, b) / weight(a, d)) / fh;
  };
  const heightToVolume = (fraction: number) => {
    if (fraction <= 0 || fraction >= 1) return Math.max(0, Math.min(1, fraction));
    const h = fraction * fh;
    const { a, b, base, height, start } = sections.find(s => s.base + s.height >= h)!;
    const d = a + (b - a) * (h - base) / height;
    return (start + (h - base) * weight(a, d)) / volume;
  };

  const outline = (wall: number) => {
    const side = (sign: number) => profile.map(([y, d], i) =>
      `${50 + sign * (d! / 2 + wall)} ${y! + (i === 0 ? wall : 0)}`);
    return "M " + [...side(-1).reverse(), ...side(1)].join(" L ");
  };
  const mouthAreaCm2 = capacity_ml / height_cm * (3 * fh * mouth ** 2 / volume);
  return {
    ix: 50 - iw / 2, iw, by, rimY, rimInset: 50 - mouth / 2, fh,
    fullAtL: capacity_ml / 1000, capacity_ml, svgW, heightCm: height_cm,
    mouthAreaCm2, mouthMm: 20 * Math.sqrt(mouthAreaCm2 / Math.PI),
    sections, volumeToHeight, heightToVolume, glass: outline(1) + foot, inner: outline(0) + " Z",
  };
}

export const KINDS: Record<string, Glassware> = {
  beaker: glassware(dimensions.beaker),
  flask: glassware(dimensions.flask),
  wide_flask: glassware(dimensions.wide_flask),
  tube: glassware(dimensions.tube, 90),
  cylinder: glassware(dimensions.cylinder, 90, " M 30 130 L 70 130"),
  crucible: glassware(dimensions.crucible),
};

/** Capacity to inside height. The 250 mL design keeps its original token. */
export const FLASK_SIZES = { 250: 125, 500: 200, 750: 250 } as const;
export type FlaskSize = keyof typeof FLASK_SIZES;

export const FLASK_LIMITS = { mouth: [12, 42], neck: [10, 45], shoulder: [10, 60] } as const;

/** A parametric flask travels with the ordinary new-vessel command.
 * The three fields are inside diameter, straight neck and shoulder in mm.
 * Require the canonical spelling so malformed labels never acquire a size. */
export function customFlaskKind(mouthMm: number, neckMm: number, shoulderMm: number, capacity: FlaskSize = 250): string {
  const values = [mouthMm, neckMm, shoulderMm];
  const within = (value: number, [lo, hi]: readonly [number, number]) =>
    Number.isInteger(value) && value >= lo && value <= hi;
  if (!Number.isInteger(capacity) || !Object.hasOwn(FLASK_SIZES, capacity) || !within(mouthMm, FLASK_LIMITS.mouth) || !within(neckMm, FLASK_LIMITS.neck) ||
    !within(shoulderMm, FLASK_LIMITS.shoulder)) {
    throw new RangeError("Invalid flask dimensions");
  }
  if (capacity !== 250) values.push(capacity, FLASK_SIZES[capacity]);
  return "flask_" + values.join("_");
}

const custom = new Map<string, Glassware>();

/** Lookup without a fallback for a measurement. Unknown labels must not
 * acquire a pretend beaker diameter in the comparison table. */
export function knownGlass(label: string): Glassware | undefined {
  if (Object.hasOwn(KINDS, label)) return KINDS[label];
  const cached = custom.get(label);
  if (cached) return cached;
  if (label.startsWith("flask_p_")) {
    const p = parseProfile(label);
    if (!p) return undefined;
    const geometry = glassware(profileSpec(p)!);
    if (custom.size >= 64) custom.delete(custom.keys().next().value!);
    custom.set(label, geometry);
    return geometry;
  }
  const fields = /^flask_(\d\d)_(\d\d)_(\d\d)(?:_(\d{3})_(\d{3}))?$/.exec(label);
  if (!fields) return undefined;
  const d = Number(fields[1]), n = Number(fields[2]), s = Number(fields[3]);
  const capacity = Number(fields[4] ?? 250) as FlaskSize;
  const height = FLASK_SIZES[capacity];
  try {
    if (customFlaskKind(d, n, s, capacity) !== label) return undefined;
  } catch {
    return undefined;
  }

  // Solve the sum of the four frustum volumes for the body diameter.
  // The heel widens from 84% over 3 mm. The neck and shoulder can then
  // vary independently at the chosen height and capacity.
  const a = height - n - s - 3 + (.84 ** 2 + .84 + 1) + s / 3;
  const b = s * d / 3;
  const c = (n + s / 3) * d ** 2 - 4000 * capacity / Math.PI;
  const body = (Math.sqrt(b * b - 4 * a * c) - b) / (2 * a);
  const k = 119 / height;
  const station = (height: number, diameter: number) => [127 - k * height, k * diameter];
  const geometry = glassware({
    capacity_ml: capacity, height_cm: height / 10,
    profile: [station(0, .84 * body), station(3, body), station(height - n - s, body),
      station(height - n, d), station(height, d)],
  });
  // Moving the controls can visit thousands of combinations.
  if (custom.size >= 64) custom.delete(custom.keys().next().value!);
  custom.set(label, geometry);
  return geometry;
}

/** The shared frame is as tall as the tallest custom design. Leave stock
 * glassware at its usual scale since its art has independent axis scales. */
export function flaskFrame(labels: readonly string[]): number {
  return labels.reduce((max, label) => label.startsWith("flask_")
    ? Math.max(max, knownGlass(label)?.heightCm ?? 0) : max, 0);
}

export function flaskScale(label: string, frameCm: number): number {
  if (!label.startsWith("flask_") || !(frameCm > 0)) return 1;
  return Math.min(1, (knownGlass(label)?.heightCm ?? frameCm) / frameCm);
}

export function glassFor(label: string): Glassware {
  return knownGlass(label) ?? KINDS.beaker!;
}

export const VESSEL_NAMES = {
  beaker: "beaker",
  flask: "Narrow-neck flask",
  wide_flask: "Wide-neck flask",
  tube: "test tube",
  cylinder: "cylinder",
  crucible: "crucible",
} as const;

/** Built-in kinds have readable names. Preserve a learner's own label. */
export function vesselName(label: string): string {
  if (label.startsWith("flask_") && knownGlass(label)) return "flask";
  return Object.hasOwn(VESSEL_NAMES, label) ? VESSEL_NAMES[label as keyof typeof VESSEL_NAMES] : label;
}

/** Height below a layer boundary, given its cumulative share by volume.
 * Normalise to the visible fill so trace magnification and overfill clips
 * leave the top of the last layer exactly at the drawn meniscus. */
export function layerHeight(g: Glassware, fill: number, share: number): number {
  if (share <= 0 || fill <= 0) return 0;
  if (share >= 1) return fill;
  return g.fh * g.volumeToHeight(share * g.heightToVolume(fill / g.fh));
}

/** Both renderers use the same head, including the minimum visible film. */
export function headHeight(g: Glassware, surfaceY: number, liquidL: number, foamL: number, overflowing: boolean): number {
  if (!(foamL > 0)) return 0;
  const room = Math.max(0, surfaceY - g.rimY);
  if (overflowing) return room;
  const top = g.by - fillHeight(g, liquidL + foamL, 0);
  return Math.min(room, Math.max(1.6, surfaceY - top));
}

/**
 * Pixel fill height for a given volume in litres, respecting the kind's
 * volume→height profile. Clamps to [minPx, fh].
 */
export function fillHeight(g: Glassware, volume_l: number, minPx = 6): number {
  if (volume_l <= 0) return 0;
  const vFrac = Math.min(1, volume_l / g.fullAtL);
  const hFrac = g.volumeToHeight(vFrac);
  return Math.max(minPx, hFrac * g.fh);
}

/** Display height for a settled solid volume. Trace layers would be sub-pixel
 * at bench scale, so sqrt scaling supplies a perceptual magnifier while
 * remaining zero-safe, monotone, capacity-aware, and capped below the liquid
 * body. The exact engine volume stays attached to each rendered layer. */
export function depositDisplayHeight(g: Glassware, volume_l: number): number {
  if (volume_l <= 0) return 0;
  const fraction = Math.min(1, volume_l / g.fullAtL);
  return Math.min(g.fh * 0.28, Math.max(1.25, Math.sqrt(fraction) * g.fh * 0.42));
}

/**
 * Cylinder graduation ticks: returns {y, label} for each graduation line.
 * Ticks are spaced at equal volume intervals and placed using the kind's
 * volume→height profile (linear for a cylinder, but correct for any shape).
 */
export function graduationTicks(
  g: Glassware,
  count = 5,
): { y: number; ml: number }[] {
  const ticks: { y: number; ml: number }[] = [];
  for (let i = 1; i <= count; i++) {
    const vFrac = i / count;
    const hFrac = g.volumeToHeight(vFrac);
    const y = g.by - hFrac * g.fh;
    ticks.push({ y: Math.round(y * 10) / 10, ml: Math.round(vFrac * g.capacity_ml) });
  }
  return ticks;
}

/**
 * The lowest y an absolute-coordinate silhouette path reaches. Every `inner`
 * path is M/L/Q/Z over absolute coordinate pairs, so the y values are simply
 * every second number.
 */
export function innerFloor(inner: string): number {
  const nums = (inner.match(/-?\d+(\.\d+)?/g) ?? []).map(Number);
  let floor = -Infinity;
  for (let i = 1; i < nums.length; i += 2) floor = Math.max(floor, nums[i]!);
  return floor;
}

/** Proportional settled layers, top-to-bottom. The supplied engine volumes
 * determine each share while the returned rectangles tile [by-solidH, by]
 * exactly, including the last floating-point remainder. */
export function solidLayers(
  volumes: readonly number[],
  solidH: number,
  by: number,
): { y: number; h: number }[] {
  const weights = volumes.map((volume) => Math.max(0, volume));
  const total = weights.reduce((sum, volume) => sum + volume, 0);
  if (weights.length === 0 || total <= 0 || solidH <= 0) return [];
  let y = by - solidH;
  return weights.map((volume, index) => {
    const h = index === weights.length - 1 ? by - y : solidH * volume / total;
    const layer = { y, h };
    y += h;
    return layer;
  });
}

export function settledSolidVolume(solid: SceneSolid): number {
  return (solid.volume_l ?? solid.moles * 0.01) * (solid.settled_fraction ?? 1);
}

/** Match the visible bed so a phase animation can start at its previous height. */
export function solidBed(g: Glassware, solids: readonly SceneSolid[]) {
  const visible = solids.filter((solid) => !solid.represented_by_bulk_object).slice(0, 3);
  const volumes = visible.map(settledSolidVolume);
  const height = depositDisplayHeight(g, volumes.reduce((sum, volume) => sum + volume, 0));
  const layers = solidLayers(volumes, height, g.by);
  return { visible, height, layers };
}

/** Place both rods through the opening and end them in the liquid. */
export function electrodeLayout(g: Glassware, liquidHeight: number) {
  const offset = Math.min(g.iw * .28, (50 - g.rimInset) * .64);
  const top = Math.max(23, g.rimY + 1);
  const surface = g.by - liquidHeight;
  const tip = g.by - liquidHeight * .24;
  return { anodeX: 50 - offset, cathodeX: 50 + offset, top, tip, surface, wetTop: Math.max(top, surface) };
}

export type ElectrodeLayout = ReturnType<typeof electrodeLayout>;
