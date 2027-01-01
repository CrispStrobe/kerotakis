/**
 * GUI-059: effect magnitudes — maps engine event amounts onto visual
 * scale factors for the vessel's transient effects. Every factor names
 * its source event field so the link is auditable.
 *
 * Types and timing windows live in `./magnitudes/types`, and physical/visual
 * scaling functions live in `./magnitudes/scaling`. Every public export is
 * re-exported here so callers keep a single import surface.
 */
export type {
  AdsorptionRun,
  AutoignitionGapRun,
  BubbleRideRun,
  CentrifugePopulation,
  CentrifugeRun,
  ChromatographyBand,
  ConsumptionRun,
  CorrosionRun,
  DecayRun,
  DidNotIgniteReason,
  DidNotIgniteRun,
  DilutionRun,
  DistillationRun,
  DrainRun,
  Effect,
  ElectrodeGas,
  ElectrolysisRun,
  EmulsionRun,
  EngineEvent,
  ExothermRun,
  ExtractionRun,
  ExtractionSolute,
  FermentationRun,
  FilterResidue,
  FlameStarvedRun,
  FoamRun,
  GasProductionRun,
  GasTestRun,
  GelSetRun,
  GrindRun,
  HeadspaceEquilibriumRun,
  HeadspacePartitionRun,
  HeadspaceRun,
  HydrationRun,
  InspectionAppearance,
  IrradiationRun,
  MagneticRun,
  MagneticSolid,
  MixThermalRun,
  NeutralisationRun,
  NuclideSpikeRun,
  OsmosisRun,
  PhaseChangeRun,
  PlatingRun,
  PolymerRun,
  PressureControlRun,
  ReactionRun,
  SaturationRun,
  SettlingPopulation,
  SettlingRun,
  SolidYield,
  SolutePartitionRun,
  SpillRun,
  StirredSolid,
  StirRun,
  SweepRun,
  ThermalEquilibriumRun,
  ThermalRun,
  ThickeningRun,
  UvRun,
  WaftRun,
} from "./magnitudes/types";
export {
  EFFECT_WINDOW_MS,
  effectWindowMs,
  INSTRUMENT_READING_MS,
  STIR_READOUT_MS,
  VENT_WISP_MS,
} from "./magnitudes/types";
export type { DepositParticles } from "./magnitudes/scaling";
export {
  activityIntensity,
  adsorptionDarkening,
  AIR_OXYGEN_FRACTION,
  autoignitionApproach,
  bubblePeriodS,
  bubbleRideLift,
  compressedVolumeL,
  condensationFilm,
  consumptionRemainder,
  corrosionBloom,
  decayTicks,
  depositParticles,
  dewPointK,
  effervescenceStrength,
  electrodePairBubbles,
  exothermGlow,
  FALLBACK_MOLAR_VOLUME_L,
  flameGutter,
  foamSpillScale,
  gelStep,
  grindGrains,
  headspaceVolumeL,
  INCANDESCENCE_ONSET_K,
  incandescence,
  LIFETIME_FLOOR_MS,
  LIFETIME_MAX_MS,
  LIFETIME_REAL_TIME_CEILING_MS,
  liquidGasEffect,
  mixThermalBands,
  modelledLifetimeMs,
  neutralisationMarks,
  NORMAL_BOILING_K,
  osmoticSwell,
  partitionTint,
  phaseKind,
  platingThickness,
  reactionExtent,
  shearResistance,
  soluteSplit,
  substrateClearing,
  supersaturationHaze,
  sweepPeriodS,
  thermalWarmth,
  unlitSmoke,
  vapourIntensity,
  VISIBLE_BUBBLE_MOLES,
} from "./magnitudes/scaling";


import type { Effect, EngineEvent } from "./magnitudes/types";
import { chemistryEffectFromEvent } from "./magnitudes/chemistryEvents";
import { physicalEffectFromEvent } from "./magnitudes/physicalEvents";

/**
 * Map one engine event to a visual effect with magnitude.
 * Returns null if the event kind has no visual mapping.
 */
export function effectFromEvent(e: EngineEvent): Effect | null {
  const kind = String(e.event ?? "");
  const now = Date.now();
  return chemistryEffectFromEvent(e, kind, now) ?? physicalEffectFromEvent(e, kind, now);
}

/**
 * Vessel ID from an event — events use `vessel`, `from`, or `into`.
 */
export function vesselOf(e: EngineEvent): number {
  return Number(e.vessel ?? e.from ?? e.into ?? e.anode ?? e.positive ?? 0);
}
