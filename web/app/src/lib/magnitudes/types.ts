import type { FoamPulse } from "../foamPulse";
import type { EmulsionPlayback } from "../emulsionMotion";

/**
 * GUI-059: effect magnitudes — maps engine event amounts onto visual
 * scale factors for the vessel's transient effects. Every factor names
 * its source event field so the link is auditable.
 *
 * All scale functions return a number in [0, 1] that the Vessel component
 * uses as a CSS variable. 0 = minimum visible, 1 = maximum (clamp).
 */

import type { LiquidState } from "../fx/liquidState";

/** The shape of an engine event, loosely typed (serde JSON). */
export type EngineEvent = Record<string, unknown>;

/** One engine-computed chromatography peak, retained for physical playback. */
export interface ChromatographyBand {
  species: string;
  retentionTimeS: number;
  widthS: number;
  relativeArea: number;
  partitionK: number;
}

/** The typed result of looking closely, as computed by the appearance model. */
export interface InspectionAppearance {
  liquidRgb?: [number, number, number];
  cloudiness: number;
  deposit?: { species: string; rgb: [number, number, number] };
  bubbling: boolean;
}

/** A solid physically retained by filter paper, captured from the engine scene. */
export interface FilterResidue {
  species: string;
  name: string;
  moles: number;
  colour: string;
}

/** Engine-computed still cut used to configure the physical rig. */
export interface DistillationRun {
  cutMoles: number;
  waterMoles: number;
  ethanolMoles: number;
  startK: number;
  endK: number;
  stages: number;
  energyKj: number;
  azeotropic: boolean;
}

/** Lower-layer cut emitted by the separatory-funnel operator. */
export interface DrainRun {
  solvent: string;
  moles: number;
  lowerColour?: string;
  upperColour?: string;
  lowerVolumeL?: number;
  upperVolumeL?: number;
}

export interface MagneticSolid {
  species: string;
  name: string;
  moles: number;
  colour: string;
}

/** Engine classification plus pre-transfer physical inventory. */
export interface MagneticRun {
  attractedSpecies: string[];
  remainedSpecies: string[];
  attracted: MagneticSolid[];
}

export interface SettlingPopulation {
  species: string;
  particleDiameterUm: number;
  terminalSpeedMS: number;
  distanceM: number;
  separatedFraction: number;
  direction: string;
  colour?: string;
}

/** Stokes-law gravity settling emitted while bench time advances. */
export interface SettlingRun {
  seconds: number;
  populations: SettlingPopulation[];
}

export interface CentrifugePopulation extends SettlingPopulation {
  particleSizeAssumed: boolean;
  particleDensityKgM3: number;
  suspendedFraction?: number;
}

export interface CentrifugeRun {
  rpm: number;
  seconds: number;
  rotorRadiusM: number;
  rcf: number;
  sampleMassG: number;
  counterbalanceG: number;
  imbalanceG: number;
  fluidDensityKgM3: number;
  dynamicViscosityPaS: number;
  populations: CentrifugePopulation[];
  stateCoupled: boolean;
}

export interface StirredSolid {
  species: string;
  name: string;
  moles: number;
  colour: string;
  liftedFraction: number;
}

export interface StirRun {
  rpm: number;
  seconds: number;
  barLengthM: number;
  tipSpeedMS: number;
  resuspendedFraction: number;
  rateCoupled: boolean;
  solids: StirredSolid[];
}

export interface GasTestRun {
  test: "pop" | "glowing_splint" | "limewater" | "damp_litmus" | "damp_blue_litmus" | string;
  positive: boolean;
  notes: string;
}

export interface WaftRun {
  notes: { species: string; description: string }[];
}

export interface PressureControlRun {
  pressurePa: number;
  initialVolumeL: number;
  trappedGasMoles: number;
}

export interface DilutionRun {
  volumeL: number;
  waterMoles: number;
}

export interface SweepRun {
  pressurePa: number;
}

export interface IrradiationRun {
  wavelengthNm: number;
  irradianceWM2: number;
  photolysisCoupled: boolean;
}

export interface ElectrodeGas {
  species: string;
  moles: number;
}

export interface ElectrolysisRun {
  species: string;
  amps: number;
  seconds: number;
  coulombs: number;
  electronMoles: number;
  productMoles: number;
  grams: number;
  electronsPerIon: number;
  /**
   * GUI-099: what actually comes off each end of the cell, from the engine's
   * own half-reactions. Hydrogen leaves the cathode twice as fast as oxygen
   * leaves the anode, and until the engine carried both halves the bench had
   * to size both electrodes by the charge they shared — correct, but blind
   * to the one ratio the experiment exists to show. Undefined for a log
   * written before the fields existed.
   */
  anodeSpecies?: string;
  anodeMoles?: number;
  cathodeSpecies?: string;
  cathodeMoles?: number;
  anodeGas?: ElectrodeGas;
  cathodeGas?: ElectrodeGas;
  deposit?: { name: string; moles: number; colour: string };
  /**
   * Fraction of the delivered charge that reached `species`.
   *
   * Faraday's law is exact from charge to moles and says nothing about how
   * the charge was shared out, so a bench that shows only the mass has
   * quietly claimed every electron did the one job. The engine omits this
   * field when it resolved no loss, which is why it defaults to 1 here —
   * and a 1 means "upper bound", not "measured".
   */
  currentEfficiency: number;
}

export interface ThermalRun {
  heating: boolean;
  requestedJ: number;
  deliveredJ: number;
  timeCoupled: boolean;
}

/** Engine-owned surface receiving material after a spill or breakage. */
export interface SpillRun {
  surface: "bench" | "tray" | "floor" | string;
  location: string;
  fraction: number;
}

/**
 * The engine's own numbers for one solid appearing in or leaving a vessel,
 * gathered from the event (species, moles) and the scene row that owns the
 * substance (pure-solid volume, colour). `molarVolumeLPerMol` is what makes
 * a mole of a fluffy hydroxide draw bigger than a mole of a dense sulfate.
 */
export interface SolidYield {
  species: string;
  name: string;
  /** Moles that precipitated or dissolved this step. */
  moles: number;
  /** Registry mass ÷ density, litres per mole. */
  molarVolumeLPerMol: number;
  /** `moles × molarVolumeLPerMol`, the volume the step actually moved. */
  volumeL: number;
  /** The species' own colour, as a CSS value. */
  colour?: string;
}

/**
 * The gas above the liquid: how much room it takes up, and what set that.
 * `volumeL` is the engine's own figure where an event carried one
 * (`vessel_sealed.headspace_volume`), and otherwise the ideal-gas volume
 * the trapped moles occupy at the held pressure and the vessel temperature.
 */
export interface HeadspaceRun {
  volumeL: number;
  moles: number;
  /** The held pressure, where the event stated one. */
  pressurePa?: number;
  /** The temperature the volume was computed at, where one was stated. */
  temperatureK?: number;
  /**
   * Where the volume came from: `"scene"` is the engine's standing
   * `headspace_volume_l`, `"engine"` a volume an event named at the moment
   * it happened, `"ideal-gas"` the client's own `V = nRT/P`.
   */
  source: "scene" | "engine" | "ideal-gas";
}

/**
 * One engine-computed phase transition. `atK` is the temperature the engine
 * actually used — a boiling plateau already carrying its pressure and
 * colligative shifts — so the stage can hold the boil at the engine's
 * number instead of a hard-coded 373 K.
 */
export interface PhaseChangeRun {
  species: string;
  /** Phase left, engine wire tag: solid | liquid | gas. */
  from: string;
  /** Phase entered, engine wire tag. */
  to: string;
  /** Transition temperature used, K. */
  atK: number;
  /** K away from the pure solvent's transition; negative when solutes lowered it. */
  shiftedByK: number;
  /** Previous and final positions of this material in the drawn solid bed. */
  bed?: {
    before: { y: number; h: number };
    after: { y: number; h: number };
    colour: string;
  };
  /** Vessel pressure that set the boiling point, kPa — routed boils only. */
  pressureKpa?: number;
  /** Which correlation answered, or why none did — routed boils only. */
  route?: string;
  /** The saturation model's own name from its pack row — routed boils only. */
  model?: string;
  /**
   * GUI-099: which of the six transitions the ENGINE says this is —
   * `melting`, `freezing`, `boiling`, `condensation`, `sublimation`,
   * `deposition`. Dry ice going straight to fog is a `to: gas` with no
   * liquid, no bubbles and no plateau, and a client reading `to` alone drew
   * it as a rolling boil. Undefined in a log written before the field.
   */
  kind?: string;
  /** Moles that changed phase in this step, where the engine said. */
  moles?: number;
}

/** Engine-computed dispersion of one liquid inside another. */
export interface EmulsionRun {
  material: string;
  fromDispersedFraction: number;
  toDispersedFraction: number;
  dispersedVolumeL: number;
  /** Seconds for half the dispersed phase to coalesce back out. */
  halfLifeSeconds: number;
  playback?: EmulsionPlayback;
}

/** Engine-computed anaerobic run: what the yeast ate, made, and how long for. */
export interface FermentationRun {
  sucroseMoles: number;
  ethanolMoles: number;
  carbonDioxideMoles: number;
  activeYeastGrams: number;
  seconds: number;
  /** `carbon_dioxide_moles ÷ seconds` — the rate the bubbling follows. */
  molesPerSecond: number;
}

/** Engine-computed production rate for a gas-forming reaction. */
export interface GasProductionRun {
  molesPerSecond: number;
}

/**
 * What heating did to a polymer object, and why (GUI-131).
 *
 * The whole of `chains-slide-networks-do-not` is the DIFFERENCE between
 * two materials at the same temperature, and the bench drew the same
 * heated block for both. So the fields the drawing needs are the ones
 * that differ: the state reached, whether the thing is a cross-linked
 * network or loose chains, and whether it comes back when it cools.
 */
export interface PolymerRun {
  /** `rigid`, `softened` or `charred`, as the engine decided. */
  state: "rigid" | "softened" | "charred";
  /** The recipe's display name, matched against the scene's bulk object. */
  material: string;
  /** A network has no melt to reach; chains do. This IS the lesson. */
  crossLinked: boolean;
  /** Softening comes back when it cools. Charring does not. */
  reversible: boolean;
  temperatureK: number;
  thresholdK: number;
  /** Kelvin past the wall — negative when the wall was never reached. */
  overK: number;
}

/** One solute's share of a solvent extraction, as the engine split it. */
export interface ExtractionSolute {
  species: string;
  extracted: number;
  remaining: number;
  /** Fraction taken across all stages, 0-1. */
  stagedEfficiency: number;
  singleStageEfficiency?: number;
}

/** The engine's final aqueous and solvent shares and equal-budget comparison. */
export interface ExtractionRun {
  solvent: string;
  totalSolventMoles: number;
  stages: number;
  solutes: ExtractionSolute[];
  retained: { species: string; moles: number }[];
}

/** Engine-computed persistence of a newly formed foam head. */
export interface FoamRun {
  /** Seconds in which the modeled foam head falls to half its height. */
  halfLifeSeconds: number;
}

/** Engine-computed transmission of one UV band through a sample. */
export interface UvRun {
  material: string;
  wavelengthNm: number;
  band: string;
  /** Fraction of the incident light that got through, 0–1. */
  transmittedFraction: number;
  mechanism: string;
}

/**
 * Engine-computed Henry's-law split of one volatile between the liquid and
 * an owned headspace. `gasFraction` is the share of the species' whole
 * inventory now sitting in the gas — the standing state, which is what
 * tints the band — while `toGas` is only which way this one step went,
 * which is what points the arrows.
 */
export interface HeadspacePartitionRun {
  species: string;
  /** `true`: liquid → headspace this step; `false`: headspace → liquid. */
  toGas: boolean;
  /** Moles that crossed. */
  moles: number;
  /** Share of the species' whole inventory now in the headspace, 0–1. */
  gasFraction: number;
  /** Equilibrium partial pressure, Pa. */
  partialPressurePa: number;
  /** Henry's constant at the vessel temperature, mol/(L·atm). */
  henryMolPerLAtm: number;
  /** Provenance of the coefficient, for the tooltip. */
  source: string;
}

/**
 * The gas/liquid equilibrium a finite headspace settled at: the pressure a
 * gauge would read and the moles that are holding it there. Two numbers
 * that have to agree with the piston drawn from the same headspace, which
 * is the whole point of showing them together.
 */
export interface HeadspaceEquilibriumRun {
  pressurePa: number;
  totalMoles: number;
}

/**
 * How far past its own limit a solution is holding a solid. The engine
 * refuses to precipitate it — that is what makes rock candy possible — so
 * the only honest visual is the distance itself, and `ratio` is it.
 */
export interface SaturationRun {
  species: string;
  /** What is in solution now, mol. */
  dissolved: number;
  /** What this much solvent holds at this temperature, mol. */
  capacity: number;
  /** `dissolved ÷ capacity`; 1 is saturation, above it is metastable. */
  ratio: number;
  /** `dissolved − capacity`, the moles the solvent should not be holding. */
  excessMoles: number;
}

/**
 * The engine's corrosion verdict together with how far it has already got.
 * The extent is an amount and never a rate — the rate lives in the
 * kinetics registry and arrives as `Reacted` — so what it can size is a
 * picture of a nail that is *already* rusted, not one rusting faster.
 */
export interface CorrosionRun {
  species: string;
  corroding: boolean;
  why: string;
  /** Moles of the metal now locked in its oxide, where the engine knew. */
  corrodedMoles?: number;
  /** That over all the metal the vessel holds in either form, 0–1. */
  corrodedFraction?: number;
}

/**
 * One kinetic interval: how far a curated reaction ran, and over how much
 * bench time. The pair is the point — the same tenth of a mole in one
 * second and in one hour are different observations.
 */
export interface ReactionRun {
  reaction: string;
  equation: string;
  moles: number;
  seconds: number;
  /** `moles ÷ seconds`, the extent rate the tempo follows. */
  molesPerSecond: number;
  /** The catalyst in force, where one was. */
  catalyst?: string;
  /** Activation energy actually used, J/mol. */
  activationEnergyJPerMol: number;
}

/** Heat a curated kinetic reaction let go during one interval. */
export interface ExothermRun {
  reaction: string;
  energyJ: number;
}

/**
 * KID-13, the dancing raisin. `liftGasFraction` is the attached gas volume,
 * as a fraction of the object's own volume, needed before it goes up —
 * zero meaning it floats unaided, which is the case the visual must not
 * draw bubbles for.
 */
export interface BubbleRideRun {
  object: string;
  objectDensityGPerMl: number;
  liquidDensityGPerMl: number;
  liftGasFraction: number;
}

/**
 * BRD-032: what the sorbent took and what the beaker still holds. Both
 * halves travel because neither can be read without the other — "the
 * charcoal adsorbed the dye" is exactly the sentence that misleads.
 */
export interface AdsorptionRun {
  sorbate: string;
  sorbent: string;
  /** Moles now held on the surface. */
  heldMoles: number;
  /** Moles still in solution, which is what a filtration would pour. */
  stillDissolvedMoles: number;
  /** The isotherm's own unit, mg of sorbate per g of sorbent. */
  loadingMgPerG: number;
  /** What the curated isotherm does not claim. */
  boundary: string;
}

/**
 * A shear-thickening mixture pushed. Nothing reacts and no mole moves:
 * this is how the mixture *responds*, which is why the only honest visual
 * is resistance to the thing doing the pushing.
 */
export interface ThickeningRun {
  solid: string;
  /** 0 at the onset mixture, 1 at the full one. */
  strength: number;
  solidMassFraction: number;
  tipSpeedMS: number;
  /** Sheared hard enough to thicken, rather than merely stirred. */
  shearedHard: boolean;
}

/** Moles of acidity cancelled — the commonest reaction in a school lab. */
export interface NeutralisationRun {
  moles: number;
}

/**
 * KID-12: the flame went out because of the AIR, not the fuel. A candle
 * under a jar quits while roughly four fifths of the jar's oxygen is
 * still there, so `oxygenFraction` is the number that contradicts "it
 * used up all the oxygen", and `burnedMoles` says how much fuel it
 * managed first — zero meaning it never caught at all.
 */
export interface FlameStarvedRun {
  fuel: string;
  burnedMoles: number;
  oxygenFraction: number;
}

/**
 * BRD-041: a fuel standing in air, warm, and below the temperature it
 * would light itself at. Nothing burns, and that is the answer — so the
 * only thing to draw is the gap.
 */
export interface AutoignitionGapRun {
  fuel: string;
  autoignitionK: number;
  temperatureK: number;
  /** `autoignitionK − temperatureK`, the K still to go. */
  gapK: number;
}

/**
 * Why an ignition source found nothing to take. Mirrors the engine's
 * `DidNotIgniteReason`, snake_case as it arrives on the wire.
 */
export type DidNotIgniteReason =
  | "no_fuel"
  | "no_oxygen"
  | "below_autoignition"
  | "below_flash_point"
  | "vapour_too_thin"
  | "surface_only"
  | "sugar_barrier"
  | "not_modelled";

/**
 * A flame held to a vessel, and nothing. The audit's last open row: the
 * event carried a vessel id and nothing else, so there was no quantity
 * for a visual to be a function of. `reason` says which absence this is
 * and `fuelMoles` is what the one drawable absence scales by; `gapK` is
 * how far short of catching the candidate stands, and is 0 wherever the
 * reason is not the temperature.
 */
export interface DidNotIgniteRun {
  reason: DidNotIgniteReason;
  /** Empty where there was no candidate at all — the `no_fuel` case. */
  fuel: string;
  fuelMoles: number;
  oxygenFraction: number;
  gapK: number;
}

/** A radionuclide tracer's opening activity — what the Geiger will read. */
export interface NuclideSpikeRun {
  nuclide: string;
  moles: number;
  activityBq: number;
}

/**
 * A neutral solute split between two layers on its computed partition
 * coefficient. `fractionLower` is the share that sat in the lower layer,
 * and so the share that left when the stopcock opened.
 */
export interface SolutePartitionRun {
  species: string;
  fractionLower: number;
}

/**
 * Water crossing a membrane. The sign is the whole observation: an egg in
 * syrup shrinks and an egg in water swells, and both are the same event.
 */
export interface OsmosisRun {
  material: string;
  waterMoles: number;
  massChangeG: number;
}

/**
 * A settled thermal equilibrium. `holdsNothing` matters more than the
 * temperature does: the burn consumed everything, and the number beside
 * it is the exhaust's rather than the glass's — which reached a reader
 * once as "thermal equilibrium at 2496 °C" over an empty beaker.
 */
export interface ThermalEquilibriumRun {
  temperatureK: number;
  reactionEnergyJ?: number;
  holdsNothing: boolean;
}

/** A metal coming out of solution onto a more reactive one. */
export interface PlatingRun {
  species: string;
  onto: string;
  moles: number;
}

/**
 * What went, and what is left. The remainder is optional on purpose: the
 * event used to carry only what went, and "is used up" claimed a
 * completeness it could not see — half a magnesium ribbon beside its
 * plated copper was reported gone. Absent means the emitter did not say,
 * and the visual must then claim no remainder either.
 */
export interface ConsumptionRun {
  species: string;
  moles: number;
  remainingMoles?: number;
}

/** A solid ground finer: the size of the grains and the area they expose. */
export interface GrindRun {
  species: string;
  diameterUm: number;
  solidMoles: number;
  surfaceAreaM2: number;
  /** False until a heterogeneous kinetic law actually consumes this area. */
  rateCoupled: boolean;
}

/** One parcel of parent that became daughter while bench time ran. */
export interface DecayRun {
  parent: string;
  daughter: string;
  mode: string;
  moles: number;
  halfLifeS: number;
  /** `ln2 ÷ half-life × moles`, the decay rate the ticks follow. */
  molesPerSecond: number;
}

/**
 * KID-14: the sol→gel step itself. The standing gel body is the scene's
 * business; this is the *transition*, which is the thing a learner is
 * watching for and the thing the stage never drew.
 */
export interface GelSetRun {
  polymer: string;
  crosslinker: string;
  fromGelledFraction: number;
  toGelledFraction: number;
  polymerGrams: number;
  crosslinkerMoles: number;
}

/**
 * The adiabatic balance behind a pour-together: the two starting
 * temperatures and the one they settled at. The event carries all three
 * so a client can explain the outcome without reconstructing pre-step
 * state — and the stage used none of them.
 */
export interface MixThermalRun {
  temperatureAK: number;
  temperatureBK: number;
  temperatureIntoK: number;
}

/**
 * EXP-33: water leaving a hydrate, or going back into it. `atK` is the
 * temperature the engine drove it off at, which is what makes the steam a
 * claim rather than a decoration.
 */
export interface HydrationRun {
  hydrate: string;
  anhydrous: string;
  formulaUnits: number;
  waterMoles: number;
  /** Temperature the water left at, K. Absent on rehydration. */
  atK?: number;
  /** `true` when the water went OUT. */
  drivingOff: boolean;
}

/**
 * How long an instrument's reading stays on the vessel.
 *
 * 2.5 s, which is what this was, is long enough to notice something
 * flickered and not long enough to read it — the owner's words from the
 * German deploy were "too shortly and too tiny". Six seconds is a reading
 * you can look up from your phone and back at; the next command replaces
 * it either way, because a newer reading of the same instrument wins.
 *
 * ONE value, imported by both halves: `session.svelte.ts` stamps it on the
 * effect (which is what decides when the effect is dropped from the array)
 * and `Vessel.svelte` uses it as the drawing window. Split, they disagree
 * and the shorter one silently governs — which is exactly what happened
 * here: the drawing window was 2.5 s and the effect lived 4 s.
 */
export const INSTRUMENT_READING_MS = 6000;

/** A visual effect with magnitude, produced by {@link effectFromEvent}. */
/** How long something just added is seen falling in and starting to spread;
 *  `LiquidFx` draws it, so it has no row in the vessel's window table. */
export const ADDITION_MS = 900;

/**
 * How long each kind of effect is drawn when the ENGINE did not say.
 *
 * Every one of these was a numeric literal at its call site in
 * `Vessel.svelte` — 58 of them across 55 kinds — and the second argument
 * to `latestEffect`/`active`/`mag` is a FALLBACK: `effectAlive` uses
 * `effect.durationMs ?? withinMs`, so the engine's own duration wins
 * wherever it supplies one. Scattered, the fallbacks had no way to be
 * compared, and two kinds quietly disagreed with themselves.
 *
 * Gathering them buys two things beyond tidiness. A disagreement becomes
 * visible instead of invisible. And `Session.settleMs` can pace the
 * catalogue runner by what a step ACTUALLY drew — a burst at 1800 ms and
 * a bubble ride at 9000 are different waits — where before it used one
 * flat number for every effect because it had nowhere to look one up.
 *
 * These are milliseconds of DRAWING, not of chemistry. The engine's
 * `durationMs` is the modelled lifetime and is always preferred; this is
 * how long a picture stays up when nothing modelled says otherwise.
 */
export const EFFECT_WINDOW_MS: Readonly<Record<string, number>> = {
  absorb: 2600,
  // The nine instrument READOUTS share one window on purpose and have
  // since before this table: a reading is a reading, and showing the
  // thermometer's for longer than the balance's would be a claim about
  // instruments that nobody makes. Referenced rather than copied, so the
  // group stays a group.
  balance: INSTRUMENT_READING_MS,
  calorimeter: INSTRUMENT_READING_MS,
  conductivity_meter: INSTRUMENT_READING_MS,
  geiger_counter: INSTRUMENT_READING_MS,
  ph_probe: INSTRUMENT_READING_MS,
  pressure_gauge: INSTRUMENT_READING_MS,
  thermometer: INSTRUMENT_READING_MS,
  uvvis: INSTRUMENT_READING_MS,
  volume_meter: INSTRUMENT_READING_MS,
  ferment: 9000,
  flame_test: 3000,
  gas_test: 4500,
  adsorb: 5200,
  "below-autoignition": 4600,
  boil: 3200,
  "bubble-ride": 9000,
  burst: 1800,
  chromatograph: 5200,
  consume: 4200,
  cool: 2200,
  corrode: 5000,
  curdle: 2600,
  decay: 6000,
  dehydrate: 4200,
  "did-not-ignite": 4200,
  dissolve: 1400,
  drip: 2400,
  electrolyse: 8000,
  emulsify: 9000,
  evaporate: 2500,
  exotherm: 4200,
  "flame-starve": 4600,
  foam: 3000,
  freeze: 2200,
  "gel-set": 3600,
  grind: 4600,
  "headspace-equilibrium": 4200,
  "headspace-partition": 4200,
  heat: 2200,
  ignite: 3000,
  inspect: 4500,
  irradiate: 4200,
  "magic-milk": 3000,
  melt: 3200,
  neutralise: 3000,
  osmosis: 6000,
  plate: 4200,
  polymer: 4200,
  // Lifted, poured, set back: `POUR_MS` in `fx/pourMotion.ts`.
  pour: 2700,
  precipitate: 1800,
  react: 5200,
  regulate: 4500,
  rehydrate: 4200,
  seal: 4000,
  settle: 8000,
  "solute-partition": 5000,
  spike: 5000,
  sublimate: 3200,
  supersaturate: 5200,
  "surface-spread": 2600,
  sweep: 3800,
  swirl: 2200,
  "thermal-equilibrium": 5000,
  thicken: 3600,
  uv: 4600,
  vent: 4000,
  waft: 4200,
};

/**
 * The two windows that are deliberately NOT their kind's, named so they
 * cannot be mistaken for the drift they looked like.
 *
 * `swirl` was written three ways — 8000, 2200 and 2000 — and `vent` two.
 * Reading the call sites, only two of those five are a second thing:
 *
 *   - a stir READOUT outlives the stirring. The motion is over in a
 *     couple of seconds; the engine's shear numbers beside the glass are
 *     what the reader is still looking at.
 *   - the wisps ABOVE the rim are shorter than the fizz inside the
 *     liquid. Gas that has left the vessel is gone sooner than gas still
 *     coming out of solution.
 *
 * The third — `swirl` at 2000 for the vortex against 2200 for the motion
 * — was drift, 200 ms apart with no reason at either site, and is now
 * simply the kind's window.
 */
export const STIR_READOUT_MS = 8000;
export const VENT_WISP_MS = 2600;
export const GAS_REPORT_PAIR_MS = 100;

/** The drawing window for one kind, or a middling default for a kind
 *  nobody has given one. */
export function effectWindowMs(kind: string): number {
  return EFFECT_WINDOW_MS[kind] ?? 4000;
}

export interface Effect {
  kind: string;
  at: number;
  /** Visible lifetime for time-bearing operations, derived from engine seconds. */
  durationMs?: number;
  /** 0–1 visual intensity, from the event's amount field. */
  magnitude: number;
  /** Engine-accepted transfer fraction. Visuals may scale to this value,
   * but must never infer or revise it from pointer travel or animation. */
  acceptedTransferFraction?: number;
  /** Flame colour CSS value, if the event carries one. */
  flameColour?: string;
  /** Source and destination for spatial bench effects such as pouring. */
  source?: number;
  target?: number;
  /** Computed endpoint, used by thermal presentation without duplicating state. */
  temperatureK?: number;
  /** Starting point paired with temperatureK by a temperature_changed event. */
  temperatureFromK?: number;
  /** Scalar emitted by an engine-owned measurement event. */
  reading?: number;
  /** Unit emitted with the measurement. */
  unit?: string;
  /** Engine-owned chromatography result; presentation only normalises its axes. */
  bands?: ChromatographyBand[];
  voidTimeS?: number;
  plates?: number;
  outsideMethod?: string[];
  appearance?: InspectionAppearance;
  /** Physical setup connecting source and target vessels. */
  operation?: "pour" | "filter" | "drain" | "magnet" | "distil" | "cell" | "extract";
  /** Computed pre-transfer source-liquid colour, captured before scene replacement. */
  fluidColour?: string;
  /** Source liquid shown passing through the filter after an accepted transfer. */
  filtrateVolumeL?: number;
  /** Suspended solids separated from that source liquid. */
  filterResidue?: FilterResidue[];
  /** Both liquids of a pour as the scene had them before it. */
  liquidBefore?: { source: LiquidState; target: LiquidState };
  /** What was just put in: enough to show it falling, and nothing else. */
  addition?: { phase: "liquid" | "solid" | "none"; colour?: [number, number, number] };
  /** Boiling range, column and energy bill emitted by the VLE solver. */
  distillation?: DistillationRun;
  /** Engine-selected lower layer and its pre-drain scene colours. */
  drain?: DrainRun;
  /** Solids selected by the engine's magnetic-property data. */
  magnetic?: MagneticRun;
  settling?: SettlingRun;
  centrifuge?: CentrifugeRun;
  stir?: StirRun;
  gasTest?: GasTestRun;
  waft?: WaftRun;
  pressureControl?: PressureControlRun;
  dilution?: DilutionRun;
  sweep?: SweepRun;
  irradiation?: IrradiationRun;
  electrolysis?: ElectrolysisRun;
  thermal?: ThermalRun;
  /** Presentation metadata only; the engine remains owner of spilled material. */
  spill?: SpillRun;
  /** Engine-computed transition, including the temperature it happened at. */
  phase?: PhaseChangeRun;
  /** The engine's species id, where the event names one substance. */
  species?: string;
  /** Engine-owned amount and molar volume of a solid appearing or leaving. */
  solid?: SolidYield;
  /** Engine-owned headspace, for the lid and the piston. */
  headspace?: HeadspaceRun;
  /** Engine-owned dispersion, for the droplet field. */
  emulsion?: EmulsionRun;
  /** Engine-owned anaerobic run, for the slow bubbling. */
  fermentation?: FermentationRun;
  /** Engine-owned gas production rate, for bubble cadence. */
  gasProduction?: GasProductionRun;
  /** Engine-owned foam half-life, for collapse timing. */
  foam?: FoamRun;
  foamPulse?: FoamPulse;
  /** Only a manual replay restarts standing foam from the liquid line. */
  foamReplay?: number;
  /** What heat did to a polymer object, and whether it can come back. */
  polymer?: PolymerRun;
  /** The staged split a solvent extraction computed. */
  extraction?: ExtractionRun;
  /** Engine-owned UV transmission, for the beam. */
  uv?: UvRun;
  /** Engine-owned Henry's-law split, for the headspace tint and arrows. */
  headspacePartition?: HeadspacePartitionRun;
  /** Engine-settled headspace pressure and amount, for the gauge. */
  headspaceEquilibrium?: HeadspaceEquilibriumRun;
  /** Engine-owned distance past saturation, for the haze. */
  saturation?: SaturationRun;
  /** Engine-read corrosion extent, for the bloom on the metal. */
  corrosion?: CorrosionRun;
  /** Engine-computed kinetic interval, for the extent readout and tempo. */
  reaction?: ReactionRun;
  /** Engine-computed heat let go, for the exotherm halo. */
  exotherm?: ExothermRun;
  /** Engine-computed lift threshold, for the riding object. */
  bubbleRide?: BubbleRideRun;
  /** Engine-computed sorbent loading and remainder, for the darkening. */
  adsorption?: AdsorptionRun;
  /** Engine-computed shear response, for the resisting stirrer. */
  thickening?: ThickeningRun;
  /** Engine-computed acidity cancelled, for the neutralisation marks. */
  neutralisation?: NeutralisationRun;
  /** Engine-computed oxygen the flame quit at, for the guttering flame. */
  flameStarved?: FlameStarvedRun;
  /** Engine-computed distance to autoignition, for the gap bar. */
  autoignitionGap?: AutoignitionGapRun;
  /** Engine-named absence, for the wisp over a fuel that did not take. */
  didNotIgnite?: DidNotIgniteRun;
  /** Engine-computed opening activity, for the tracer ticks. */
  nuclideSpike?: NuclideSpikeRun;
  /** Engine-computed solute split, for the dots across the two layers. */
  solutePartition?: SolutePartitionRun;
  /** Engine-computed water crossing a membrane, for the swelling. */
  osmosis?: OsmosisRun;
  /** Engine-settled temperature, for the equilibrium badge. */
  thermalEquilibrium?: ThermalEquilibriumRun;
  /** Engine-computed deposit, for the plating's thickness. */
  plating?: PlatingRun;
  /** Engine-computed amount gone and, where known, what is left. */
  consumption?: ConsumptionRun;
  /** Engine-computed grain size and exposed area, for the powder. */
  grind?: GrindRun;
  /** Engine-computed decay parcel and half-life, for the ticks. */
  decay?: DecayRun;
  /** Engine-computed sol→gel step, for the setting front. */
  gelSet?: GelSetRun;
  /** Engine-computed adiabatic balance, for the meeting streams. */
  mixThermal?: MixThermalRun;
  /** Engine-computed water leaving or returning to a hydrate. */
  hydration?: HydrationRun;
}
