import { effectWindowMs, GAS_REPORT_PAIR_MS, type Effect, type EngineEvent } from "./types";

/**
 * Compress the spill into drawing space, using the vessel as the ruler.
 * Below one fiftieth of a vessel-full the response is nearly linear, so
 * even the first trickle can wet the lip. Above it the logarithm leaves
 * room for large eruptions up to twenty vessel-fulls. Both renderers use
 * this same scale for standing spill and for the increase on each step.
 */
export function foamSpillScale(overflowLiters: number, vesselFullLiters: number): number {
  if (!(overflowLiters > 0)) return 0;
  const fraction = overflowLiters / Math.max(0.01, vesselFullLiters);
  return Math.log1p(50 * Math.min(20, fraction)) / Math.log1p(50 * 20);
}

/** Clamp `x` into [0, 1], scaling linearly from `lo` to `hi`. */
export function scale(x: number, lo: number, hi: number): number {
  if (hi <= lo) return x >= lo ? 1 : 0;
  return Math.max(0, Math.min(1, (x - lo) / (hi - lo)));
}

/**
 * How long a drawing should stay on screen, given the duration the model
 * itself puts on the phenomenon.
 *
 * GUI-116. `Vessel.svelte` reads every effect through
 * `latestEffect(kind, withinMs)`, and `withinMs` is only a FALLBACK: the
 * live window is `effect.durationMs ?? withinMs`. So the honest place to
 * decide how long an eruption lasts is here, beside the factors that
 * decide how big it is, and under the same rule — the number has to come
 * off a field the engine computed.
 *
 * The bounds are measured, not chosen for roundness:
 *
 *   - **What the model produces.** The apparatus forms in `apparatus.ts`
 *     accept `seconds` in 1 … 3600 for stir, heat, cool and centrifuge
 *     (1 … 300 for a burner exposure), and the seven foam-stabiliser
 *     half-lives in the shipped registry are exactly 90, 100, 120, 180,
 *     300, 1800 and 3600 s. So the span a bench can ask for is 1 s to one
 *     hour — three and a half decades.
 *   - **What the screen can spend.** Every looping effect in the vessel
 *     runs a cycle between 0.8 s (`drip-fall`) and 4 s (`bubble-ride`);
 *     the effect clock ticks at 100 ms. Below about a second the learner
 *     sees a fragment of one loop, which is why the shortest window
 *     already in the file is 1200 ms — that is the floor.
 *   - **Where real time has to stop.** 12 000 ms is the longest window
 *     this app already uses (`ferment`, whose comment says "hours of
 *     bench time compressed to a watchable window"), so that is where
 *     one-to-one ends.
 *
 * Hence the shape: **real time while real time is watchable**, so a four
 * second settling really does take four seconds and the drawing is not
 * lying about a duration it could have honoured; a log tail above it, so
 * an hour still outlasts a minute on screen — by 1.5x rather than by 60x,
 * because past the ceiling the job of the number is ORDER, not duration.
 * The tail adds at most half the watchable window again: 18 000 ms at
 * 3600 s, the largest figure either the forms or the registry produce.
 *
 * Unbounded was the state before this: `foam_changed` set
 * `durationMs = half_life_seconds * 1000` with nothing on either end, and
 * since a foam event only ever fires when a stabiliser is present, that
 * was never under 90 000 ms and reached 3 600 000 ms. A foam drawing —
 * and its `rising` class — stayed live for between a minute and a half
 * and a full hour after the foam had gone. The `latestEffect("foam",
 * 3000)` the roadmap cites as the defect is in fact unreachable code.
 */
export const LIFETIME_FLOOR_MS = 1200;
export const LIFETIME_REAL_TIME_CEILING_MS = 12_000;
export const LIFETIME_MAX_MS = 18_000;
/** The largest duration the forms accept and the longest shipped half-life. */
const LIFETIME_MODEL_MAX_S = 3600;

export function modelledLifetimeMs(modelSeconds: number, fallbackMs: number): number {
  if (!Number.isFinite(modelSeconds) || modelSeconds <= 0) return fallbackMs;
  const ms = modelSeconds * 1000;
  if (ms <= LIFETIME_FLOOR_MS) return LIFETIME_FLOOR_MS;
  if (ms <= LIFETIME_REAL_TIME_CEILING_MS) return ms;
  const ceilingS = LIFETIME_REAL_TIME_CEILING_MS / 1000;
  const past = Math.log10(modelSeconds / ceilingS);
  const span = Math.log10(LIFETIME_MODEL_MAX_S / ceilingS);
  return LIFETIME_REAL_TIME_CEILING_MS
    + (LIFETIME_MAX_MS - LIFETIME_REAL_TIME_CEILING_MS) * Math.min(1, past / span);
}

/**
 * Named-colour → CSS colour for flame rendering.
 * Keys match the engine's `FlameTest.colour` / `Ignited.flame` strings.
 */
const FLAME_COLOURS: Record<string, string> = {
  lilac: "#c8a2c8",
  violet: "#9b30ff",
  yellow: "#ffd700",
  orange: "#ff8c00",
  "brick-red": "#cb4154",
  red: "#ff2400",
  green: "#00e676",
  "blue-green": "#0dbf8c",
  blue: "#1e90ff",
  crimson: "#dc143c",
  white: "#ffffff",
};
const FLAME_KEYS = Object.keys(FLAME_COLOURS).sort((a, b) => b.length - a.length);

export function flameCss(colour: unknown): string | undefined {
  const phrase = String(colour ?? "").trim().toLowerCase();
  if (!phrase) return undefined;
  const key = FLAME_COLOURS[phrase] ? phrase : FLAME_KEYS.find((candidate) => phrase.includes(candidate));
  return key ? FLAME_COLOURS[key] : undefined;
}

// ── Per-event-kind magnitude extractors ──────────────────────────────
// Each returns [magnitude, flameColour?]. The magnitude tracks a single
// event field named in the comment; the constants bound what "small" and
// "large" look like on the bench.

// event.moles — GasEvolved: 0.001 mol is a wisp, 0.1 mol is vigorous.
// event.moles — GasEvolved/GasContained: a millimole is a few beads on
// the glass, a tenth of a mole is a rolling fizz. Logarithmic on purpose:
// a spoon of baking soda in vinegar makes ~0.01 mol of CO₂ (a quarter of
// a litre of gas), which the old linear ramp drew as two shy bubbles.
export function gasMag(e: EngineEvent): number {
  const moles = Number(e.moles ?? 0);
  if (!(moles > 0)) return 0;
  return scale(Math.log10(moles), Math.log10(0.001), Math.log10(0.1));
}

// event.moles — Precipitated: 0.0005 mol is a few specks, 0.05 mol is
// a heavy snowfall.
export function precipMag(e: EngineEvent): number {
  return scale(Number(e.moles ?? 0), 0.0005, 0.05);
}

// event.moles — Evaporated/Distilled: 0.01 mol is gentle, 0.5 mol is
// a rolling boil. Shared with the boil so the plume and the bubbles are
// sized by one number (see `vapourIntensity`).
export function steamMag(e: EngineEvent): number {
  const moles = Number(e.moles ?? 0) + Number(e.water ?? 0) + Number(e.ethanol ?? 0);
  return vapourIntensity(moles);
}

// event.fraction — Transferred: the visible stream follows the amount
// the engine says actually moved, not the control's requested amount.
export function transferMag(e: EngineEvent): number {
  return scale(Number(e.fraction ?? 0.5), 0.02, 1);
}

// event.from/to (Kelvin) — a 2 K nudge is subtle; 150 K is dramatic.
export function thermalMag(e: EngineEvent): number {
  return scale(Math.abs(Number(e.to ?? e.temperature ?? 0) - Number(e.from ?? e.temperature ?? 0)), 2, 150);
}

// event.moles — Electrolysed: 0.0001 mol is a trickle, 0.01 mol is
// vigorous bubbling.
export function electroMag(e: EngineEvent): number {
  return scale(Number(e.moles ?? 0), 0.0001, 0.01);
}

// event.fraction_a + event.fraction_b — Mixed: total pour fraction
// from 0 (nothing moved) to 1 (both vessels emptied).
export function mixMag(e: EngineEvent): number {
  const a = Number(e.fraction_a ?? 0);
  const b = Number(e.fraction_b ?? 0);
  return scale(a + b, 0.1, 1.5);
}

// event.tip_speed_m_s — a 25 mm bar at 50 rpm is a gentle turn;
// 2000 rpm is the configured bench maximum. The animation follows the
// physical linear speed emitted by the engine, not the requested UI value.
export function stirMag(e: EngineEvent): number {
  return scale(Number(e.tip_speed_m_s ?? 0), 0.065, 2.62);
}

// event.surface_area_m2 — useful powder areas span orders of magnitude.
// 0.001 m² is a few coarse grains; 10 m² is a fine powder.
export function grindMag(e: EngineEvent): number {
  const area = Math.max(0.001, Number(e.surface_area_m2 ?? 0.001));
  return scale(Math.log10(area), -3, 1);
}

// event.rcf — rotor blur follows computed centrifugal acceleration. A small
// classroom spinner starts near 10×g; the configured mini-centrifuge tops out
// around 20,000×g depending on radius.
export function centrifugeMag(e: EngineEvent): number {
  const rcf = Math.max(10, Number(e.rcf ?? 10));
  return scale(Math.log10(rcf), 1, 4.3);
}

// event.volume (Liters) — Diluted: 0.01 L is a squirt, 0.5 L is a flood.
export function diluteMag(e: EngineEvent): number {
  return scale(Number(e.volume ?? 0), 0.01, 0.5);
}

// event.energy_j — Ignited: 100 J is a small flash and 50 kJ fills the
// available flame envelope. FlameTest has no combustion energy of its own,
// so it stays a restrained burner flame. Colour always comes from
// event.flame / event.colour.
export function flameMag(e: EngineEvent): [number, string | undefined] {
  const css = flameCss(e.flame ?? e.colour);
  const magnitude = e.event === "ignited"
    ? (e.energy_j === undefined ? 0.35 : scale(Number(e.energy_j), 100, 50_000))
    : 0.28;
  return [magnitude, css];
}

/**
 * Water's normal boiling point, K. Used only while no engine phase event is
 * live: `state_changed` carries the plateau the solver actually held the
 * vessel at (pressure shift and colligative elevation already in it), and
 * that number wins whenever it is on the bench. Scene v1 has no standing
 * `boiling_point_k`, so between events the stage falls back to pure water at
 * one atmosphere rather than inventing a correlation of its own.
 */
export const NORMAL_BOILING_K = 373.15;

/** Below this the bench draws no incandescence: a solid is merely hot. */
export const INCANDESCENCE_ONSET_K = 800;

/**
 * Vapour intensity from the moles of vapour a step actually made.
 * A hundredth of a mole (≈0.25 L of steam) is a gentle simmer; half a
 * mole is a rolling boil. Monotone and bounded in [0, 1].
 */
export function vapourIntensity(moles: number): number {
  return scale(moles, 0.01, 0.5);
}

/**
 * Visible incandescence of a body at `temperatureK`, or null when it glows
 * only in the infrared. `fraction` is how strongly the glow reads (0 at the
 * onset, 1 by white heat); `rgb` is the colour, from the standard
 * blackbody-locus approximation to Planck's law — deep red at 800 K,
 * orange near 1500 K, amber near 2500 K, near-white above 3500 K.
 */
export function incandescence(
  temperatureK: number,
): { fraction: number; rgb: [number, number, number] } | null {
  if (!(temperatureK >= INCANDESCENCE_ONSET_K)) return null;
  const t = Math.min(temperatureK, 6500) / 100;
  const byte = (value: number) => Math.max(0, Math.min(255, Math.round(value)));
  const red = t <= 66 ? 255 : byte(329.698_727_446 * Math.pow(t - 60, -0.133_204_759_2));
  const green = t <= 66
    ? byte(99.470_802_586_1 * Math.log(t) - 161.119_568_166_1)
    : byte(288.122_169_528_3 * Math.pow(t - 60, -0.075_514_849_2));
  const blue = t >= 66 ? 255 : t <= 19 ? 0 : byte(138.517_731_223_1 * Math.log(t - 10) - 305.044_792_730_7);
  return {
    fraction: scale(temperatureK, INCANDESCENCE_ONSET_K, 2000),
    rgb: [byte(red), byte(green), byte(blue)],
  };
}

/**
 * Dew point of air at `ambientK` and `relativeHumidity` (0–1), by the
 * Magnus–Tetens approximation. Room air at 20 °C and 50 % RH dews at
 * about 9 °C — which is why a beaker of ice water beads and a beaker of
 * tap water does not.
 */
export function dewPointK(ambientK: number, relativeHumidity: number): number {
  const a = 17.62;
  const b = 243.12;
  const celsius = ambientK - 273.15;
  const rh = Math.max(0.001, Math.min(1, relativeHumidity));
  const gamma = Math.log(rh) + (a * celsius) / (b + celsius);
  return b * gamma / (a - gamma) + 273.15;
}

/**
 * How heavily a vessel wall at `surfaceK` beads with condensation, 0–1:
 * nothing until the glass is below the room's dew point, saturated 15 K
 * below it. Returns 0 once the wall is below freezing, where the same
 * water arrives as frost and the frost layer draws it instead.
 */
export function condensationFilm(
  surfaceK: number,
  ambientK = 293.15,
  relativeHumidity = 0.5,
): number {
  if (surfaceK < 273.15) return 0;
  return scale(dewPointK(ambientK, relativeHumidity) - surfaceK, 0, 15);
}

/** event.shifted_by — a fraction of a kelvin is invisible; 20 K is a big shift. */
export function phaseMag(e: EngineEvent): number {
  return scale(Math.abs(Number(e.shifted_by ?? 0)), 0.05, 20);
}

/**
 * The visual kind one engine phase transition asks for.
 *
 * The engine's own `kind` wins where it is on the wire: `to: "gas"` alone
 * cannot tell dry-ice fog from a rolling boil, and reading it as a boil is
 * exactly what the bench did. `from`/`to` remain the fallback for a log
 * written before the engine named its transitions.
 */
export function phaseKind(from: string, to: string, kind?: string): string {
  switch (kind) {
    case "boiling":
      return "boil";
    case "freezing":
      return "freeze";
    case "melting":
      return "melt";
    case "condensation":
      return "condense";
    case "sublimation":
      return "sublimate";
    case "deposition":
      return "deposit";
  }
  if (to === "gas") return from === "solid" ? "sublimate" : "boil";
  if (to === "solid") return from === "gas" ? "deposit" : "freeze";
  if (to === "liquid") return from === "gas" ? "condense" : "melt";
  return "phase-change";
}

/** Molar gas constant, J/(mol·K). */
const GAS_CONSTANT_J_PER_MOL_K = 8.314_462_618;

/**
 * A typical ionic solid's molar volume, L/mol, used only when the scene has
 * no row for the species — which happens when a solid dissolves completely
 * in the same step it is reported. Calcite is 0.0369, gypsum 0.0745, halite
 * 0.0270; 0.030 sits in the middle of that and is never the number a visual
 * claims when the real one is available.
 */
export const FALLBACK_MOLAR_VOLUME_L = 0.03;

/**
 * The volume `moles` of ideal gas occupies at `pressurePa` and
 * `temperatureK`, in litres. This is what moves a floating piston: hold the
 * pressure and add gas and it rises, squeeze the same gas harder and it
 * falls. Returns 0 for a non-positive pressure or amount.
 */
export function headspaceVolumeL(
  moles: number,
  temperatureK: number,
  pressurePa: number,
): number {
  if (!(moles > 0) || !(temperatureK > 0) || !(pressurePa > 0)) return 0;
  return (moles * GAS_CONSTANT_J_PER_MOL_K * temperatureK) / pressurePa * 1000;
}

/**
 * Boyle's law: what a gas that filled `volumeAtReferenceL` at
 * `referencePressurePa` shrinks (or swells) to at `pressurePa`, isothermally.
 * The standing fallback for a pressure-controlled vessel between events —
 * the scene carries `pressure_pa` but not the trapped moles, so this is what
 * keeps the piston in the right place once the event window has closed.
 */
export function compressedVolumeL(
  volumeAtReferenceL: number,
  pressurePa: number,
  referencePressurePa = 101_325,
): number {
  if (!(volumeAtReferenceL > 0) || !(pressurePa > 0)) return 0;
  return volumeAtReferenceL * (referencePressurePa / pressurePa);
}

/** One deposit drawn as grains: how many, and how big each one is. */
export interface DepositParticles {
  count: number;
  /** Volume of a single drawn grain, litres. */
  particleVolumeL: number;
  /** Grain radius relative to a 10 µL reference grain; bounded [0.5, 3]. */
  radiusScale: number;
}

/**
 * Grains for `moles` of a solid whose molar volume is `molarVolumeLPerMol`.
 *
 * The count follows the amount on a log ramp — a tenth of a millimole is a
 * few specks, a tenth of a mole is a snowfall — and the SIZE follows the
 * volume each grain then has to carry. That is the part that was missing:
 * a mole of a fluffy hydroxide occupies three times a mole of a dense
 * sulfate, and until now both drew the same 1.2 px circle.
 */
export function depositParticles(
  moles: number,
  molarVolumeLPerMol = FALLBACK_MOLAR_VOLUME_L,
): DepositParticles {
  const amount = Math.max(0, moles);
  const molar = molarVolumeLPerMol > 0 ? molarVolumeLPerMol : FALLBACK_MOLAR_VOLUME_L;
  const count = amount > 0
    ? Math.round(3 + 9 * scale(Math.log10(amount), -4, -1))
    : 0;
  const particleVolumeL = count > 0 ? (amount * molar) / count : 0;
  // A 10 µL grain is the reference; radius goes as the cube root of volume.
  const radiusScale = particleVolumeL > 0
    ? Math.max(0.5, Math.min(3, Math.cbrt(particleVolumeL / 1e-5)))
    : 0.5;
  return { count, particleVolumeL, radiusScale };
}

/**
 * Moles in one bubble a learner can actually see: about a millilitre of gas,
 * which at room conditions is ~41 µmol. Used to turn a production RATE into
 * a bubble tempo, so a ferment that makes 3 mmol of CO2 over an hour bubbles
 * once every few seconds rather than at an invented speed.
 */
export const VISIBLE_BUBBLE_MOLES = 4.1e-5;

/**
 * Seconds between visible bubbles for a gas produced at `molesPerSecond`.
 * Monotone decreasing in the rate and clamped to [0.25 s, 6 s] — below the
 * floor the eye reads a stream anyway, and above the ceiling the vessel
 * would appear inert.
 */
export function bubblePeriodS(molesPerSecond: number): number {
  if (!(molesPerSecond > 0)) return 6;
  return Math.max(0.25, Math.min(6, VISIBLE_BUBBLE_MOLES / molesPerSecond));
}

/** One release can emit a production rate followed by a boundary-crossing amount.
 * The pair shares one visual. A later unrelated release still gets its own. */
export function liquidGasEffect(effects: readonly Effect[], now: number): Effect | undefined {
  let latest: Effect | undefined;
  for (let index = effects.length - 1; index >= 0; index--) {
    const effect = effects[index]!;
    if (effect.kind !== "vent" && effect.kind !== "contain") continue;
    if (now - effect.at >= (effect.durationMs ?? effectWindowMs(effect.kind))) continue;
    if (!latest) {
      if (effect.gasProduction) return effect;
      latest = effect;
      continue;
    }
    if (latest.at - effect.at <= GAS_REPORT_PAIR_MS && effect.gasProduction
      && effect.species === latest.species && effect.reading === latest.reading) return effect;
    break;
  }
  return latest;
}

/**
 * Presentation range for gas moving through liquid. The engine's appearance
 * uses the same 0.1 mL visibility threshold at 1 atm. The rest is an
 * illustrative logarithmic scale, not a count of physical bubbles.
 */
export function effervescenceStrength(effect: Effect, liquidLitres: number, temperatureK: number, pressurePa = 101325): number {
  const moles = effect.reading ?? 0;
  const pressure = Number.isFinite(pressurePa) && pressurePa > 0 ? pressurePa : 101325;
  const gasMillilitres = moles * GAS_CONSTANT_J_PER_MOL_K * temperatureK * 1e6 / pressure;
  if (!Number.isFinite(gasMillilitres) || gasMillilitres < 0.1) return 0;
  const effectiveLiquidLitres = Math.max(0.005, liquidLitres);
  const volumeRatio = gasMillilitres / (1000 * effectiveLiquidLitres);
  const amount = Math.log1p(volumeRatio / 0.12) / Math.log1p(6 / 0.12);
  const rate = effect.gasProduction?.molesPerSecond;
  if (rate === undefined || rate <= 0) return Math.min(1, 0.02 + amount);
  // Compare volumetric flow to the same molar calibration at room conditions.
  const ratePerLitre = rate / effectiveLiquidLitres * (temperatureK / 298.15) * (101325 / pressure);
  const flow = Math.log1p(ratePerLitre / 0.025) / Math.log1p(0.5 / 0.025);
  return Math.min(1, 0.02 + 0.78 * flow + 0.2 * amount);
}

/** Split a bounded visible population by the two reported gas amounts. */
export function electrodePairBubbles(
  strength: number,
  anodeMoles = 0,
  cathodeMoles = 0,
): { anode: number; cathode: number } {
  const largest = Math.max(anodeMoles, cathodeMoles);
  if (!(largest > 0)) return { anode: 0, cathode: 0 };
  // An even maximum preserves the 2:1 water-splitting comparison in a small view.
  const count = 2 * (1 + Math.round(5 * scale(strength, 0, 1)));
  const scaled = (n: number) => n > 0 ? Math.max(1, Math.round(count * n / largest)) : 0;
  return { anode: scaled(anodeMoles), cathode: scaled(cathodeMoles) };
}

/**
 * How heavy the haze over a solution holding more than it should is.
 *
 * Zero at and below saturation, because a saturated solution looks like any
 * other one and drawing something there would be a picture of the word.
 * Above it the ratio is the whole quantity: a syrup at twice its limit is
 * the one that grows rock candy, and it reads far heavier than one a hair
 * over. Bounded at 1 so a wild ratio cannot white the vessel out.
 */
export function supersaturationHaze(dissolved: number, capacity: number): number {
  if (!Number.isFinite(dissolved) || !Number.isFinite(capacity)) return 0;
  if (!(capacity > 0) || !(dissolved > capacity)) return 0;
  return scale(dissolved / capacity, 1, 2.5);
}

/**
 * Opacity for the headspace band during a Henry's-law partition, from the
 * share of the species' whole inventory that is now gas.
 *
 * Capped below the band's own pressure tint so a fully partitioned volatile
 * darkens the headspace without blacking it out — the band still has to
 * show the piston behind it.
 */
export function partitionTint(gasFraction: number): number {
  if (!Number.isFinite(gasFraction)) return 0;
  return Math.min(1, Math.max(0, gasFraction)) * 0.45;
}

/**
 * The rust bloom on a corroding metal: how many spots, and how strongly
 * they read, from the fraction of that metal already locked in its oxide.
 *
 * An untouched nail gets nothing — the verdict "this will corrode" is not
 * yet a picture of rust — and a nail entirely gone to oxide gets the full
 * field. The count is bounded at nine so a fully corroded solid reads as a
 * texture rather than as a swarm of circles.
 */
export function corrosionBloom(fraction: number): { spots: number; strength: number } {
  if (!Number.isFinite(fraction)) return { spots: 0, strength: 0 };
  const bounded = Math.min(1, Math.max(0, fraction));
  if (bounded <= 0) return { spots: 0, strength: 0 };
  return { spots: Math.max(1, Math.round(bounded * 9)), strength: 0.18 + bounded * 0.62 };
}

/**
 * How strongly a kinetic interval reads, and how fast it ran.
 *
 * Logarithmic on the extent for the same reason the gas ramp is: a school
 * bench reaction runs a hundredth of a mole and a demonstration runs a
 * tenth, and a linear ramp draws both as nothing. The rate is the honest
 * companion — the same tenth of a mole in a second and over an hour are
 * different observations, and only the pair separates them.
 */
export function reactionExtent(
  moles: number,
  seconds: number,
): { intensity: number; molesPerSecond: number } {
  const amount = Number.isFinite(moles) ? Math.max(0, moles) : 0;
  const elapsed = Number.isFinite(seconds) ? Math.max(0, seconds) : 0;
  const intensity = amount > 0 ? scale(Math.log10(amount), Math.log10(0.0001), Math.log10(0.1)) : 0;
  return { intensity, molesPerSecond: elapsed > 0 ? amount / elapsed : 0 };
}

/**
 * The exotherm's halo, from the joules a curated reaction let go.
 *
 * Same ramp as the heat of mixing, deliberately: dissolving a spoon of
 * lye and a self-heating hand warmer are the same kind of claim about the
 * same quantity, and drawing them on two scales would say they were not.
 */
export function exothermGlow(energyJ: number): number {
  if (!Number.isFinite(energyJ)) return 0;
  return scale(Math.max(0, energyJ), 5, 5000);
}

/**
 * How many cancellation marks an acid meeting a base draws.
 *
 * `H⁺ + OH⁻ → H₂O` is the commonest reaction a school bench runs and the
 * only one that used to happen with nothing at all against it. Bounded at
 * nine so a titration's last drop and a beaker of drain cleaner differ in
 * how many marks they draw rather than in how long the browser takes.
 */
export function neutralisationMarks(moles: number): number {
  if (!Number.isFinite(moles) || !(moles > 0)) return 0;
  const ramp = scale(Math.log10(moles), Math.log10(0.0001), Math.log10(0.1));
  return Math.max(1, Math.round(1 + ramp * 8));
}

/**
 * KID-13: what has to cling to a raisin before it goes up.
 *
 * `liftGasFraction` is the engine's threshold — attached gas volume as a
 * fraction of the object's own volume — so an object that floats unaided
 * reports zero and must draw NO clinging bubbles, because the bubbles are
 * not why it is up there. The count is that threshold: the more gas the
 * object needs, the more of it has to be visibly stuck on. Time follows
 * the same number, because gathering more gas takes longer.
 */
export function bubbleRideLift(
  objectDensityGPerMl: number,
  liquidDensityGPerMl: number,
  liftGasFraction: number,
): { needsGas: boolean; clingingBubbles: number; densityRatio: number; riseSeconds: number } {
  const object = Number.isFinite(objectDensityGPerMl) ? Math.max(0, objectDensityGPerMl) : 0;
  const liquid = Number.isFinite(liquidDensityGPerMl) ? Math.max(0, liquidDensityGPerMl) : 0;
  const need = Number.isFinite(liftGasFraction) ? Math.max(0, liftGasFraction) : 0;
  const densityRatio = liquid > 0 ? object / liquid : 0;
  if (!(need > 0)) {
    return { needsGas: false, clingingBubbles: 0, densityRatio, riseSeconds: 1.2 };
  }
  const bounded = Math.min(1, need);
  return {
    needsGas: true,
    clingingBubbles: Math.max(1, Math.round(1 + bounded * 7)),
    densityRatio,
    riseSeconds: 1.2 + bounded * 8,
  };
}

/**
 * How dark the sorbent goes, and how much of the dye actually left.
 *
 * Driven by the two amounts the event insists on carrying together —
 * `held` and `still_dissolved` — because their ratio is the answer to
 * "can charcoal take a food dye out of water" and the loading alone is
 * not. No isotherm ceiling is claimed here: the wire does not carry the
 * capacity, so the darkening is the fraction removed and the loading
 * travels beside it as a readout rather than as a fraction of something
 * nobody stated.
 */
export function adsorptionDarkening(
  heldMoles: number,
  stillDissolvedMoles: number,
): { removedFraction: number; darkening: number } {
  const held = Number.isFinite(heldMoles) ? Math.max(0, heldMoles) : 0;
  const left = Number.isFinite(stillDissolvedMoles) ? Math.max(0, stillDissolvedMoles) : 0;
  const total = held + left;
  const removedFraction = total > 0 ? held / total : 0;
  return { removedFraction, darkening: 0.15 + removedFraction * 0.6 };
}

/**
 * How hard a shear-thickening mixture pushes back.
 *
 * Zero unless the engine says it was sheared HARD: oobleck stirred slowly
 * is a liquid, and drawing resistance there would be a picture of the
 * recipe rather than of what happened. Above that it is `strength`, which
 * the engine already normalises from the onset mixture to the full one.
 */
export function shearResistance(strength: number, shearedHard: boolean): number {
  if (!shearedHard || !Number.isFinite(strength)) return 0;
  return Math.min(1, Math.max(0, strength));
}

/** Oxygen's share of dry air, the fraction every flame here starts from. */
export const AIR_OXYGEN_FRACTION = 0.209;

/**
 * How starved a flame was when it quit, and whether it ever caught.
 *
 * `caught` is `burned > 0`: zero moles burned means the air was already
 * too thin to light in, which is what a carbon-dioxide extinguisher
 * makes, and drawing a flame for it would contradict the event. The
 * guttering is how far the oxygen had fallen BELOW air's own fraction —
 * not how much oxygen is left, because the point KID-12 teaches is that
 * four fifths of it still is.
 */
export function flameGutter(
  oxygenFraction: number,
  burnedMoles: number,
): { caught: boolean; guttering: number } {
  const oxygen = Number.isFinite(oxygenFraction) ? Math.max(0, oxygenFraction) : 0;
  const burned = Number.isFinite(burnedMoles) ? Math.max(0, burnedMoles) : 0;
  const guttering = Math.min(1, Math.max(0, 1 - oxygen / AIR_OXYGEN_FRACTION));
  return { caught: burned > 0, guttering };
}

/**
 * How close a warm fuel stands to lighting itself, and how far that is.
 *
 * The gap is the answer BRD-041 gives — "it would sit there" — so the bar
 * fills toward 1 as the vessel approaches the autoignition temperature
 * and never reaches it, because reaching it is a different event.
 */
export function autoignitionApproach(
  temperatureK: number,
  autoignitionK: number,
): { approach: number; gapK: number } {
  const at = Number.isFinite(autoignitionK) ? autoignitionK : 0;
  const now = Number.isFinite(temperatureK) ? temperatureK : 0;
  if (!(at > 0)) return { approach: 0, gapK: 0 };
  return { approach: Math.min(1, Math.max(0, now / at)), gapK: Math.max(0, at - now) };
}

/**
 * The wisp over a fuel a flame was held to and did not take.
 *
 * The audit's one open row. `did_not_ignite` used to carry a vessel id
 * and nothing else, so there was no quantity for a visual to be a
 * function of and the honest thing was to draw nothing at all. It now
 * carries the candidate fuel, how much of it there is and the gap to the
 * temperature it would light at, and this is the only mapping that reads
 * them.
 *
 * Two rules, and both are about NOT drawing:
 *
 * - `no_fuel` draws nothing, ever. A beaker of water has no fuel to
 *   scale anything by, and a wisp over it would invent a substance.
 * - `no_oxygen` and `not_modelled` draw nothing either. Smoke means a
 *   warm fuel giving off vapour; a smothered one is not warm and an
 *   unmodelled one is not known.
 *
 * That leaves `below_autoignition`, `below_flash_point` and `vapour_too_thin`, where the wisp is a function of the
 * fuel moles on a log ramp — a milligram of wax and a block of it are
 * not the same non-event — and is thinned by the gap, because something
 * 400 K short of catching is not visibly doing anything and something
 * 20 K short is about to.
 */
export function unlitSmoke(
  fuelMoles: number,
  gapK: number,
  reason: string,
): { draw: boolean; wisp: number } {
  const moles = Number.isFinite(fuelMoles) ? Math.max(0, fuelMoles) : 0;
  const gap = Number.isFinite(gapK) ? Math.max(0, gapK) : 0;
  const tooCool = ["below_autoignition", "below_flash_point", "vapour_too_thin"].includes(reason);
  if (!tooCool || moles <= 0) return { draw: false, wisp: 0 };
  // A milligram is barely there and a mole is a full wisp; below a
  // microgram-scale amount there is nothing to see and the ramp floors.
  const amount = scale(Math.log10(moles), -6, 0);
  // 500 K short is cold and still, 0 K short is on the point of
  // catching. Never zero while there IS fuel: the ramp only ever thins.
  const nearness = 0.25 + 0.75 * (1 - scale(gap, 0, 500));
  return { draw: true, wisp: Math.min(1, amount * nearness) };
}

/**
 * How busy a tracer's opening activity reads.
 *
 * Logarithmic over the range a school tracer spans — a becquerel is one
 * disintegration a second and a sealed teaching source is megabecquerels
 * — so the ticks separate a background whisper from a working source.
 */
export function activityIntensity(activityBq: number): number {
  if (!Number.isFinite(activityBq) || !(activityBq > 0)) return 0;
  return scale(Math.log10(activityBq), 0, 6);
}

/**
 * A solute's dots split across the two layers, from `fraction_lower`.
 *
 * The two counts always sum to `total`, because the solute did not go
 * anywhere else: a split that loses a dot is a picture of a leak.
 */
export function soluteSplit(fractionLower: number, total = 10): { lower: number; upper: number } {
  const bounded = Number.isFinite(fractionLower) ? Math.min(1, Math.max(0, fractionLower)) : 0;
  const count = Math.max(0, Math.round(total));
  const lower = Math.round(bounded * count);
  return { lower, upper: count - lower };
}

/**
 * Which way the water went, and how far it moved the object.
 *
 * The SIGN is the whole observation — an egg in syrup shrinks and an egg
 * in water swells, and both arrive as the same event — so direction is
 * reported separately from size rather than folded into one signed
 * magnitude a visual would have to unpick.
 */
export function osmoticSwell(massChangeG: number): { direction: "in" | "out" | "none"; swell: number } {
  if (!Number.isFinite(massChangeG) || massChangeG === 0) return { direction: "none", swell: 0 };
  return {
    direction: massChangeG > 0 ? "in" : "out",
    swell: scale(Math.abs(massChangeG), 0.05, 12),
  };
}

/**
 * How thick a plated coating reads, from the moles that came out.
 *
 * The event's magnitude was a hard-coded `1`, so a copper blush on a nail
 * and a nail gone orange drew the same shimmer. Logarithmic, because a
 * displacement demonstration runs a tenth of a millimole and a plating
 * cell runs a hundredth of a mole.
 */
export function platingThickness(moles: number): number {
  if (!Number.isFinite(moles) || !(moles > 0)) return 0;
  return scale(Math.log10(moles), Math.log10(0.0001), Math.log10(0.02));
}

/**
 * What is left of a ribbon being eaten, where the engine said.
 *
 * `remaining` is optional on the wire and the difference matters: absent
 * means the emitter did not know, and a visual that shrank the ribbon
 * anyway would repeat the "is used up" claim that reported half a
 * magnesium ribbon gone. So an unknown remainder draws the ribbon being
 * eaten without asserting how much of it is left.
 */
export function consumptionRemainder(
  moles: number,
  remaining?: number,
): { knownRemainder: boolean; remainingFraction: number } {
  const gone = Number.isFinite(moles) ? Math.max(0, moles) : 0;
  if (remaining === undefined || !Number.isFinite(remaining)) {
    return { knownRemainder: false, remainingFraction: 1 };
  }
  const left = Math.max(0, remaining);
  const total = gone + left;
  return { knownRemainder: true, remainingFraction: total > 0 ? left / total : 0 };
}

/**
 * The powder a grind leaves: how big each grain is and how many are drawn.
 *
 * The grain radius comes from `diameter_um`, which is the actual size the
 * engine ground to — so grinding twice draws visibly finer powder rather
 * than the same specks with a different caption. The count follows the
 * area that exposed, on a log ramp, because that is what a rate would
 * later see.
 */
export function grindGrains(
  diameterUm: number,
  surfaceAreaM2: number,
): { count: number; radius: number } {
  const diameter = Number.isFinite(diameterUm) ? Math.max(0, diameterUm) : 0;
  const area = Number.isFinite(surfaceAreaM2) ? Math.max(0, surfaceAreaM2) : 0;
  const count = area > 0 ? Math.max(3, Math.round(3 + scale(Math.log10(area), -4, 1) * 15)) : 3;
  // 1 µm reads as the smallest speck the stage can draw, 2 mm as a chip.
  const radius = 0.35 + scale(Math.log10(Math.max(1, diameter)), 0, Math.log10(2000)) * 2.4;
  return { count, radius };
}

/**
 * Seconds for one sweep-arrow cycle, from the carrier gas pressure.
 *
 * The two arrows were static whatever the sweep, which drew a purge at
 * half an atmosphere and one at five the same way. Faster at higher
 * pressure, and bounded at both ends so neither becomes a strobe nor
 * appears stopped.
 */
export function sweepPeriodS(pressurePa: number): number {
  const pressure = Number.isFinite(pressurePa) ? Math.max(0, pressurePa) : 0;
  return 2.6 - scale(pressure, 50_000, 500_000) * 2;
}

/**
 * How turbid the substrate still is, from the fraction the enzyme has
 * converted. Milk clouded with undigested lactose clears as lactase
 * works, and the clearing IS the fraction — a caption percentage beside
 * an unchanged liquid was a number nothing on the stage agreed with.
 */
export function substrateClearing(convertedFraction: number): number {
  if (!Number.isFinite(convertedFraction)) return 1;
  return 1 - Math.min(1, Math.max(0, convertedFraction));
}

/**
 * Decay ticks for a parcel that actually decayed, from the parent amount
 * and its half-life.
 *
 * `ln2 ÷ half-life × moles` is the activity — the same physics the Geiger
 * reads — so a long-lived tracer ticks slowly and a large parcel ticks
 * often, and the bench stops needing an instrument in hand before decay
 * is visible at all.
 */
export function decayTicks(
  moles: number,
  halfLifeS: number,
): { ticks: number; periodS: number; molesPerSecond: number } {
  const parcel = Number.isFinite(moles) ? Math.max(0, moles) : 0;
  const halfLife = Number.isFinite(halfLifeS) ? Math.max(0, halfLifeS) : 0;
  const molesPerSecond = halfLife > 0 && parcel > 0 ? (Math.LN2 / halfLife) * parcel : 0;
  if (!(molesPerSecond > 0)) return { ticks: 0, periodS: 6, molesPerSecond: 0 };
  const busy = scale(Math.log10(molesPerSecond), -12, -3);
  return { ticks: Math.max(1, Math.round(1 + busy * 7)), periodS: 3.2 - busy * 2.8, molesPerSecond };
}

/**
 * The sol→gel STEP, which is what the transition visual has to be a
 * function of. The standing fraction belongs to the scene and is already
 * drawn; a gel that was already set and did not move this step must show
 * no setting, or the picture claims something happened that did not.
 */
export function gelStep(
  fromFraction: number,
  toFraction: number,
): { step: number; from: number; to: number } {
  const from = Number.isFinite(fromFraction) ? Math.min(1, Math.max(0, fromFraction)) : 0;
  const to = Number.isFinite(toFraction) ? Math.min(1, Math.max(0, toFraction)) : 0;
  return { step: Math.max(0, to - from), from, to };
}

/**
 * Warmth on one shared ramp, so three temperatures drawn with it keep
 * their real order: ice water reads cold, a hot pour reads hot, and the
 * mixture reads BETWEEN them, which is the whole content of an adiabatic
 * balance and the thing a learner is asked to predict.
 */
export function thermalWarmth(temperatureK: number): number {
  if (!Number.isFinite(temperatureK)) return 0;
  return scale(temperatureK, 273.15, 373.15);
}

/**
 * The three bands of a thermal mix, and whether the settled temperature
 * actually landed between the two that made it.
 *
 * `between` is false only for a mix whose enthalpy of mixing carried it
 * outside the starting pair — which is a real result and is drawn as
 * such rather than clamped into looking ordinary.
 */
export function mixThermalBands(
  temperatureAK: number,
  temperatureBK: number,
  temperatureIntoK: number,
): { a: number; b: number; into: number; spreadK: number; between: boolean } {
  const lo = Math.min(temperatureAK, temperatureBK);
  const hi = Math.max(temperatureAK, temperatureBK);
  return {
    a: thermalWarmth(temperatureAK),
    b: thermalWarmth(temperatureBK),
    into: thermalWarmth(temperatureIntoK),
    spreadK: Number.isFinite(hi - lo) ? Math.abs(hi - lo) : 0,
    between: temperatureIntoK >= lo && temperatureIntoK <= hi,
  };
}

