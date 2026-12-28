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

import {
  ADDITION_MS,
  EFFECT_WINDOW_MS,
  effectWindowMs,
  GAS_REPORT_PAIR_MS,
  INSTRUMENT_READING_MS,
  type CentrifugePopulation,
  type ChromatographyBand,
  type DidNotIgniteReason,
  type Effect,
  type ElectrodeGas,
  type EngineEvent,
  type ExtractionSolute,
  type FilterResidue,
  type MagneticSolid,
  type SettlingPopulation,
  type SolidYield,
  type SpillRun,
  type StirredSolid,
} from "./magnitudes/types";
import {
  activityIntensity,
  adsorptionDarkening,
  autoignitionApproach,
  centrifugeMag,
  decayTicks,
  diluteMag,
  electroMag,
  exothermGlow,
  flameCss,
  flameGutter,
  flameMag,
  gasMag,
  gelStep,
  grindMag,
  mixMag,
  modelledLifetimeMs,
  osmoticSwell,
  phaseKind,
  phaseMag,
  platingThickness,
  precipMag,
  reactionExtent,
  scale,
  shearResistance,
  steamMag,
  stirMag,
  supersaturationHaze,
  thermalMag,
  transferMag,
  unlitSmoke,
  vapourIntensity,
} from "./magnitudes/scaling";

/**
 * Map one engine event to a visual effect with magnitude.
 * Returns null if the event kind has no visual mapping.
 */
export function effectFromEvent(e: EngineEvent): Effect | null {
  const kind = String(e.event ?? "");
  const now = Date.now();

  switch (kind) {
    case "gas_evolved":
      return { kind: "vent", at: now, magnitude: gasMag(e), species: String(e.species ?? ""), reading: Number(e.moles ?? 0), unit: "mol" };
    case "gas_produced": {
      const rawRate = Number(e.rate_moles_per_second ?? 0);
      const molesPerSecond = Number.isFinite(rawRate) ? Math.max(0, rawRate) : 0;
      const moles = Math.max(0, Number(e.moles ?? 0));
      return {
        kind: "vent",
        at: now,
        // Brief bursts still need a viewing window. Retain the computed
        // rate at least as long as its companion boundary-crossing report.
        durationMs: molesPerSecond > 0
          ? Math.max(effectWindowMs("vent") + GAS_REPORT_PAIR_MS, modelledLifetimeMs(moles / molesPerSecond, 4000))
          : undefined,
        magnitude: gasMag(e),
        species: String(e.species ?? ""),
        reading: Number(e.moles ?? 0),
        unit: "mol",
        gasProduction: { molesPerSecond },
      };
    }
    case "gas_contained":
      // A sealed vessel keeps its gas: the same moles, but they stay in the
      // headspace and raise the pressure instead of leaving through the mouth.
      // Unmapped before GUI-099, so a sealed flask boiling showed nothing.
      return {
        kind: "contain",
        at: now,
        durationMs: 3000,
        magnitude: gasMag(e),
        species: String(e.species ?? ""),
        reading: Number(e.moles ?? 0),
        unit: "mol",
      };
    case "gas_absorbed":
      // The mirror of `gas_evolved`: gas crossing INWARD from a boundary
      // and staying in the liquid. It changed the vessel and drew nothing.
      // Same log ramp on the same moles, so a mole in and a mole out read
      // at one scale rather than at two that happen to look similar.
      return {
        kind: "absorb",
        at: now,
        durationMs: 2600,
        magnitude: gasMag(e),
        species: String(e.species ?? ""),
        reading: Number(e.moles ?? 0),
        unit: "mol",
      };
    case "headspace_partitioned": {
      const gasFraction = Math.max(0, Math.min(1, Number(e.gas_fraction ?? 0)));
      return {
        kind: "headspace-partition",
        at: now,
        durationMs: 4200,
        // The standing share, not the step: the band shows where the
        // volatile IS, and the arrows show which way it just went.
        magnitude: gasFraction,
        species: String(e.species ?? ""),
        reading: Number(e.moles ?? 0),
        unit: "mol",
        headspacePartition: {
          species: String(e.species ?? ""),
          toGas: Boolean(e.to_gas),
          moles: Number(e.moles ?? 0),
          gasFraction,
          partialPressurePa: Number(e.partial_pressure_pa ?? 0),
          henryMolPerLAtm: Number(e.henry_mol_per_l_atm ?? 0),
          source: String(e.source ?? ""),
        },
      };
    }
    case "headspace_equilibrated": {
      const pressurePa = Math.max(0, Number(e.pressure ?? 0));
      return {
        kind: "headspace-equilibrium",
        at: now,
        durationMs: 4200,
        // A headspace that settled AT one atmosphere is unremarkable and
        // reads as nothing; the magnitude is how far over that it sits.
        magnitude: scale(pressurePa, 101_325, 500_000),
        reading: pressurePa,
        unit: "Pa",
        headspaceEquilibrium: {
          pressurePa,
          totalMoles: Math.max(0, Number(e.total_moles ?? 0)),
        },
      };
    }
    case "supersaturated": {
      const dissolved = Math.max(0, Number(e.dissolved ?? 0));
      const capacity = Math.max(0, Number(e.capacity ?? 0));
      return {
        kind: "supersaturate",
        at: now,
        durationMs: 5200,
        magnitude: supersaturationHaze(dissolved, capacity),
        species: String(e.species ?? ""),
        reading: dissolved,
        unit: "mol",
        saturation: {
          species: String(e.species ?? ""),
          dissolved,
          capacity,
          ratio: capacity > 0 ? dissolved / capacity : 0,
          excessMoles: Math.max(0, dissolved - capacity),
        },
      };
    }
    case "corroded": {
      // GUI-099: the verdict has carried an EXTENT since PR 4 and nothing
      // drew it. The magnitude is that extent and not the verdict, so a
      // nail the engine says will corrode but has not touched yet draws
      // no rust — which is what a beaker set up a second ago looks like.
      const fraction =
        e.corroded_fraction === undefined
          ? undefined
          : Math.max(0, Math.min(1, Number(e.corroded_fraction)));
      const corrodedMoles =
        e.corroded_moles === undefined ? undefined : Math.max(0, Number(e.corroded_moles));
      return {
        kind: "corrode",
        at: now,
        durationMs: 5000,
        magnitude: fraction ?? 0,
        species: String(e.species ?? ""),
        reading: corrodedMoles,
        unit: corrodedMoles === undefined ? undefined : "mol",
        corrosion: {
          species: String(e.species ?? ""),
          corroding: Boolean(e.corroding),
          why: String(e.why ?? ""),
          corrodedMoles,
          corrodedFraction: fraction,
        },
      };
    }
    case "reacted": {
      // Time passed and this is what it did. The extent and the seconds
      // travel together because the same tenth of a mole in a second and
      // over an hour are different observations, and the bench drew
      // neither of them.
      const moles = Math.max(0, Number(e.moles ?? 0));
      const seconds = Math.max(0, Number(e.seconds ?? 0));
      const extent = reactionExtent(moles, seconds);
      const catalyst = e.catalyst === undefined || e.catalyst === null ? undefined : String(e.catalyst);
      return {
        kind: "react",
        at: now,
        // The event's own `seconds`: the same tenth of a mole in a second
        // and over an hour are different observations, and the comment
        // above has said so since the field was added — but the drawing
        // lasted 5200 ms either way.
        durationMs: modelledLifetimeMs(seconds, 5200),
        magnitude: extent.intensity,
        reading: moles,
        unit: "mol",
        reaction: {
          reaction: String(e.reaction ?? ""),
          equation: String(e.equation ?? ""),
          moles,
          seconds,
          molesPerSecond: extent.molesPerSecond,
          catalyst,
          activationEnergyJPerMol: Number(e.activation_energy ?? 0),
        },
      };
    }
    // GUI-129. An organic reaction is a reaction, and it drew nothing at
    // all: `org_reacted` had no case here, no scene field and no readout,
    // so `equilibrium-can-run-backward` ran an esterification on a bench
    // that showed a beaker of liquid and never moved. Confirmed in Chrome
    // by sampling the vessel every 120 ms through the whole script — the
    // only classes that appeared were the bench's own chrome.
    //
    // It reuses `react` rather than inventing a second reaction visual,
    // because it IS one and the drawing is already parametrised by extent.
    // What it cannot supply is `seconds`: `Event::OrgReacted` carries no
    // duration, so the rate is unknown and reported as unknown rather
    // than as zero-over-something — `reactionExtent` returns 0 mol/s for
    // an elapsed time of 0, which is the same answer it gives any
    // instantaneous event.
    case "org_reacted": {
      const moles = Math.max(0, Number(e.extent ?? 0));
      const extent = reactionExtent(moles, 0);
      return {
        kind: "react",
        at: now,
        durationMs: 5200,
        magnitude: extent.intensity,
        reading: moles,
        unit: "mol",
        reaction: {
          reaction: String(e.name ?? ""),
          equation: String(e.equation ?? ""),
          moles,
          seconds: 0,
          molesPerSecond: 0,
          activationEnergyJPerMol: 0,
        },
      };
    }
    /**
     * GUI-131. `chains-slide-networks-do-not` is ABOUT the difference
     * between a thermoplastic that softens and a thermoset that does not,
     * and the bench drew the same heated block for both — recorded as a
     * gap by GUI-129's guard rather than left to be rediscovered.
     *
     * The magnitude is how far past the wall the vessel stands, not how
     * hot it is: a block ten degrees over its softening point and one two
     * hundred degrees over are different observations, and a block that
     * never reached its wall is the zero this whole experiment turns on.
     */
    case "polymer_heated": {
      const temperatureK = Number(e.temperature ?? 0);
      const thresholdK = Number(e.threshold ?? 0);
      const overK = temperatureK - thresholdK;
      const state = String(e.state ?? "rigid");
      return {
        kind: "polymer",
        at: now,
        durationMs: 4200,
        // Rigid is deliberately not zero: "nothing happened" still has to
        // be drawn, because the reader is being shown that it did not.
        magnitude: state === "rigid" ? 0.2 : scale(Math.max(0, overK), 0, 120),
        reading: temperatureK,
        unit: "K",
        polymer: {
          state: state === "softened" || state === "charred" ? state : "rigid",
          material: String(e.material ?? ""),
          crossLinked: e.cross_linked === true,
          reversible: e.reversible === true,
          temperatureK,
          thresholdK,
          overK,
        },
      };
    }
    /**
     * GUI-131. A solvent extraction moved solutes between two vessels and
     * drew no transfer — the second gap GUI-129 recorded.
     *
     * The magnitude is the BEST solute's staged efficiency, because that
     * is what the rig is for: an extraction that took 95% of the thing
     * you wanted and an extraction that took 5% are the same three
     * shake-outs and completely different results.
     */
    case "extracted": {
      const rows = Array.isArray(e.solutes) ? (e.solutes as Record<string, unknown>[]) : [];
      const solutes = rows.map((row) => ({
        species: String(row.species ?? ""),
        extracted: Number(row.extracted ?? 0),
        remaining: Number(row.remaining ?? 0),
        stagedEfficiency: Number(row.staged_efficiency ?? 0),
        singleStageEfficiency: typeof row.single_stage_efficiency === "number" ? row.single_stage_efficiency : undefined,
      }));
      const retained = Array.isArray(e.retained) ? (e.retained as Record<string, unknown>[]) : [];
      const best = solutes.reduce((most, row) => Math.max(most, row.stagedEfficiency), 0);
      const stages = Math.max(1, Number(e.stages ?? 1));
      return {
        kind: "extract",
        at: now,
        durationMs: 2400 + 420 * Math.min(5, stages),
        magnitude: Math.max(0, Math.min(1, best)),
        source: Number(e.from ?? 0),
        target: Number(e.to ?? 0),
        operation: "extract",
        extraction: {
          solvent: String(e.solvent ?? ""),
          totalSolventMoles: Number(e.total_solvent ?? 0),
          stages,
          solutes,
          retained: retained.map((row) => ({ species: String(row.species ?? ""), moles: Number(row.moles ?? 0) })),
        },
      };
    }
    case "reaction_heat_released": {
      const energyJ = Math.max(0, Number(e.energy_j ?? 0));
      return {
        kind: "exotherm",
        at: now,
        durationMs: 4200,
        magnitude: exothermGlow(energyJ),
        reading: energyJ,
        unit: "J",
        exotherm: { reaction: String(e.reaction ?? ""), energyJ },
      };
    }
    case "neutralised": {
      const moles = Math.max(0, Number(e.moles ?? 0));
      return {
        kind: "neutralise",
        at: now,
        durationMs: 3000,
        magnitude: moles > 0 ? scale(Math.log10(moles), Math.log10(0.0001), Math.log10(0.1)) : 0,
        reading: moles,
        unit: "mol",
        neutralisation: { moles },
      };
    }
    case "bubble_ride": {
      const liftGasFraction = Math.max(0, Number(e.lift_gas_fraction ?? 0));
      return {
        kind: "bubble-ride",
        at: now,
        durationMs: 9000,
        // How much gas it NEEDS is the whole observation: a raisin that
        // wants half its own volume in bubbles is the striking one.
        magnitude: Math.min(1, liftGasFraction),
        reading: liftGasFraction,
        unit: "fraction",
        bubbleRide: {
          object: String(e.object ?? ""),
          objectDensityGPerMl: Number(e.object_density_g_per_ml ?? 0),
          liquidDensityGPerMl: Number(e.liquid_density_g_per_ml ?? 0),
          liftGasFraction,
        },
      };
    }
    case "adsorbed": {
      const heldMoles = Math.max(0, Number(e.held ?? 0));
      const stillDissolvedMoles = Math.max(0, Number(e.still_dissolved ?? 0));
      const removed = adsorptionDarkening(heldMoles, stillDissolvedMoles);
      return {
        kind: "adsorb",
        at: now,
        durationMs: 5200,
        magnitude: removed.removedFraction,
        species: String(e.sorbate ?? ""),
        reading: heldMoles,
        unit: "mol",
        adsorption: {
          sorbate: String(e.sorbate ?? ""),
          sorbent: String(e.sorbent ?? ""),
          heldMoles,
          stillDissolvedMoles,
          loadingMgPerG: Number(e.loading_mg_per_g ?? 0),
          boundary: String(e.boundary ?? ""),
        },
      };
    }
    case "thickened": {
      const strength = Number(e.strength ?? 0);
      const shearedHard = Boolean(e.sheared_hard);
      return {
        kind: "thicken",
        at: now,
        durationMs: 3600,
        magnitude: shearResistance(strength, shearedHard),
        thickening: {
          solid: String(e.solid ?? ""),
          strength: Math.min(1, Math.max(0, Number.isFinite(strength) ? strength : 0)),
          solidMassFraction: Number(e.solid_mass_fraction ?? 0),
          tipSpeedMS: Number(e.tip_speed_m_s ?? 0),
          shearedHard,
        },
      };
    }
    case "flame_starved": {
      // KID-12. `burned: 0` means the flame never caught — the air was
      // already too thin to light in — so the visual must not draw one.
      const oxygenFraction = Math.max(0, Number(e.oxygen_fraction ?? 0));
      const burnedMoles = Math.max(0, Number(e.burned ?? 0));
      const gutter = flameGutter(oxygenFraction, burnedMoles);
      return {
        kind: "flame-starve",
        at: now,
        durationMs: 4600,
        magnitude: gutter.guttering,
        species: String(e.fuel ?? ""),
        reading: oxygenFraction,
        unit: "fraction",
        flameStarved: { fuel: String(e.fuel ?? ""), burnedMoles, oxygenFraction },
      };
    }
    case "below_autoignition": {
      const autoignitionK = Math.max(0, Number(e.autoignition ?? 0));
      const temperatureK = Number(e.temperature ?? 0);
      const gap = autoignitionApproach(temperatureK, autoignitionK);
      return {
        kind: "below-autoignition",
        at: now,
        durationMs: 4600,
        magnitude: gap.approach,
        species: String(e.fuel ?? ""),
        temperatureK,
        reading: gap.gapK,
        unit: "K",
        autoignitionGap: {
          fuel: String(e.fuel ?? ""),
          autoignitionK,
          temperatureK,
          gapK: gap.gapK,
        },
      };
    }
    case "did_not_ignite": {
      // The audit's one open row, closed. Everything here is optional on
      // the wire and every default is the one that draws nothing: an
      // event from before these fields existed reads as `not_modelled`
      // with no fuel, which is exactly as much as it knew.
      const reason = String(e.reason ?? "not_modelled") as DidNotIgniteReason;
      const fuelMoles = Math.max(0, Number(e.fuel_moles ?? 0));
      const gapK = Math.max(0, Number(e.gap_k ?? 0));
      const oxygenFraction = Math.max(0, Number(e.oxygen_fraction ?? 0));
      const smoke = unlitSmoke(fuelMoles, gapK, reason);
      return {
        kind: "did-not-ignite",
        at: now,
        durationMs: 4200,
        magnitude: smoke.wisp,
        species: String(e.fuel ?? ""),
        reading: fuelMoles,
        unit: "mol",
        didNotIgnite: {
          reason,
          fuel: String(e.fuel ?? ""),
          fuelMoles,
          oxygenFraction,
          gapK,
        },
      };
    }
    case "nuclide_spiked": {
      const activityBq = Math.max(0, Number(e.activity_bq ?? 0));
      return {
        kind: "spike",
        at: now,
        durationMs: 5000,
        magnitude: activityIntensity(activityBq),
        reading: activityBq,
        unit: "Bq",
        nuclideSpike: {
          nuclide: String(e.nuclide ?? ""),
          moles: Math.max(0, Number(e.moles ?? 0)),
          activityBq,
        },
      };
    }
    case "partitioned": {
      const fractionLower = Math.min(1, Math.max(0, Number(e.fraction_lower ?? 0)));
      return {
        kind: "solute-partition",
        at: now,
        durationMs: 5000,
        magnitude: fractionLower,
        species: String(e.species ?? ""),
        reading: fractionLower,
        unit: "fraction",
        solutePartition: { species: String(e.species ?? ""), fractionLower },
      };
    }
    case "osmosis_changed": {
      const massChangeG = Number(e.mass_change_g ?? 0);
      const swell = osmoticSwell(massChangeG);
      return {
        kind: "osmosis",
        at: now,
        durationMs: 6000,
        magnitude: swell.swell,
        reading: massChangeG,
        unit: "g",
        osmosis: {
          material: String(e.material ?? ""),
          waterMoles: Number(e.water_moles ?? 0),
          massChangeG,
        },
      };
    }
    case "thermal_equilibrium": {
      const temperatureK = Number(e.temperature ?? 0);
      const reactionEnergyJ =
        e.reaction_energy_j === undefined ? undefined : Number(e.reaction_energy_j);
      return {
        kind: "thermal-equilibrium",
        at: now,
        durationMs: 5000,
        // The heat the solve converted, where it could say; otherwise the
        // badge is a reading and claims no strength of its own.
        magnitude: reactionEnergyJ === undefined ? 0 : exothermGlow(reactionEnergyJ),
        temperatureK,
        reading: temperatureK,
        unit: "K",
        thermalEquilibrium: {
          temperatureK,
          reactionEnergyJ,
          holdsNothing: Boolean(e.holds_nothing),
        },
      };
    }
    case "consumed": {
      const moles = Math.max(0, Number(e.moles ?? 0));
      const remainingMoles = e.remaining === undefined || e.remaining === null
        ? undefined
        : Math.max(0, Number(e.remaining));
      return {
        kind: "consume",
        at: now,
        durationMs: 4200,
        magnitude: moles > 0 ? scale(Math.log10(moles), Math.log10(0.0001), Math.log10(0.1)) : 0,
        species: String(e.species ?? ""),
        reading: moles,
        unit: "mol",
        consumption: { species: String(e.species ?? ""), moles, remainingMoles },
      };
    }
    case "decayed": {
      const moles = Math.max(0, Number(e.moles ?? 0));
      const halfLifeS = Math.max(0, Number(e.half_life_s ?? 0));
      const ticking = decayTicks(moles, halfLifeS);
      return {
        kind: "decay",
        at: now,
        durationMs: 6000,
        // The activity, not the parcel: a long-lived tracer that barely
        // moved should not read like a hot source that did.
        magnitude: ticking.ticks > 0 ? Math.min(1, ticking.ticks / 8) : 0,
        reading: moles,
        unit: "mol",
        decay: {
          parent: String(e.parent ?? ""),
          daughter: String(e.daughter ?? ""),
          mode: String(e.mode ?? ""),
          moles,
          halfLifeS,
          molesPerSecond: ticking.molesPerSecond,
        },
      };
    }
    case "gel_formed": {
      // KID-14. The standing gel body is the scene's; this is the STEP,
      // so a gel that was already set and did not move draws no setting.
      const step = gelStep(Number(e.from_gelled_fraction ?? 0), Number(e.to_gelled_fraction ?? 0));
      return {
        kind: "gel-set",
        at: now,
        durationMs: 3600,
        magnitude: step.step,
        reading: step.to,
        unit: "fraction",
        gelSet: {
          polymer: String(e.polymer ?? ""),
          crosslinker: String(e.crosslinker ?? ""),
          fromGelledFraction: step.from,
          toGelledFraction: step.to,
          polymerGrams: Math.max(0, Number(e.polymer_grams ?? 0)),
          crosslinkerMoles: Math.max(0, Number(e.crosslinker_moles ?? 0)),
        },
      };
    }
    case "dehydrated":
    case "hydrated": {
      // EXP-33. The colour change arrives through the scene; the WATER
      // never did, so a hydrate driven off at 380 K steamed as much as
      // one that lost a drop, which is to say not at all.
      const drivingOff = kind === "dehydrated";
      const waterMoles = Math.max(0, Number(e.water ?? 0));
      const atK = e.at === undefined ? undefined : Number(e.at);
      return {
        kind: drivingOff ? "dehydrate" : "rehydrate",
        at: now,
        durationMs: 4200,
        magnitude: vapourIntensity(waterMoles),
        species: String(e.hydrate ?? ""),
        temperatureK: atK,
        reading: waterMoles,
        unit: "mol",
        hydration: {
          hydrate: String(e.hydrate ?? ""),
          anhydrous: String(e.anhydrous ?? ""),
          formulaUnits: Math.max(0, Number(e.formula_units ?? 0)),
          waterMoles,
          atK,
          drivingOff,
        },
      };
    }
    case "foam_changed": {
      const rawHalfLife = Number(e.half_life_seconds ?? 0);
      const halfLifeSeconds = Number.isFinite(rawHalfLife) ? Math.max(0, rawHalfLife) : 0;
      return {
        kind: "foam",
        at: now,
        // The foam lasts as long as the model says it lasts — bounded, see
        // `modelledLifetimeMs`. Unbounded, the seven shipped stabiliser
        // half-lives held this drawing open for 90 s to an hour.
        durationMs: modelledLifetimeMs(halfLifeSeconds, 3000),
        magnitude: scale(Number(e.height_cm ?? 0), 0.5, 30),
        foam: halfLifeSeconds > 0 ? { halfLifeSeconds } : undefined,
      };
    }
    case "surface_spread":
      return {
        kind: "surface-spread",
        at: now,
        magnitude: scale(Number(e.to_cleared_fraction ?? 0), 0.05, 0.9),
      };
    case "surface_colour_spread":
      return {
        kind: "magic-milk",
        at: now,
        magnitude: scale(Number(e.to_spread_fraction ?? 0), 0.05, 0.9),
      };
    case "curdling_changed":
      return {
        kind: "curdle",
        at: now,
        magnitude: scale(Number(e.separation_progress ?? 0), 0.01, 1),
      };
    case "precipitated":
      return {
        kind: "precipitate",
        at: now,
        magnitude: precipMag(e),
        species: String(e.species ?? ""),
        reading: Number(e.moles ?? 0),
        unit: "mol",
      };
    case "evaporated":
      return {
        kind: "evaporate",
        at: now,
        magnitude: steamMag(e),
        species: String(e.species ?? ""),
        reading: Number(e.moles ?? 0),
        unit: "mol",
      };
    case "distilled": {
      const waterMoles = Number(e.water ?? 0);
      const ethanolMoles = Number(e.ethanol ?? 0);
      const cutMoles = Array.isArray(e.components) && e.components.length
        ? e.components.reduce((sum, component) => Array.isArray(component) ? sum + Number(component[1]) : sum, 0)
        : waterMoles + ethanolMoles;
      const magnitude = Math.min(1, Math.log1p(Math.max(0, cutMoles) / .02) / Math.log1p(5 / .02));
      return {
        kind: "evaporate",
        at: now,
        magnitude,
        durationMs: 2600 + Math.round(1600 * magnitude),
        source: Number(e.from ?? 0),
        target: Number(e.to ?? 0),
        operation: "distil",
        distillation: {
          cutMoles,
          waterMoles,
          ethanolMoles,
          startK: Number(e.at ?? 0),
          endK: Number(e.ended ?? e.at ?? 0),
          stages: Math.max(1, Number(e.stages ?? 1)),
          energyKj: Math.max(0, Number(e.energy_kj ?? 0)),
          azeotropic: Boolean(e.azeotropic),
        },
      };
    }
    case "electrolysed":
      return {
        kind: "electrolyse",
        at: now,
        magnitude: electroMag(e),
        durationMs: modelledLifetimeMs(Number(e.seconds ?? 0), 2200),
        electrolysis: {
          species: String(e.species ?? ""),
          amps: Number(e.amps ?? 0),
          seconds: Number(e.seconds ?? 0),
          coulombs: Number(e.coulombs ?? 0),
          electronMoles: Number(e.electrons ?? 0),
          productMoles: Number(e.moles ?? 0),
          grams: Number(e.grams ?? 0),
          electronsPerIon: Number(e.per_ion ?? 0),
          anodeSpecies: e.anode_species === undefined ? undefined : String(e.anode_species),
          anodeMoles: e.anode_moles === undefined ? undefined : Number(e.anode_moles),
          cathodeSpecies: e.cathode_species === undefined ? undefined : String(e.cathode_species),
          cathodeMoles: e.cathode_moles === undefined ? undefined : Number(e.cathode_moles),
          currentEfficiency: Number(e.current_efficiency ?? 1),
        },
      };
    case "mixed":
      // The three temperatures the adiabatic balance used were on the wire
      // and unused: the swirl said how MUCH poured and nothing said what
      // happened thermally when the two streams met.
      return {
        kind: "swirl",
        at: now,
        magnitude: mixMag(e),
        source: Number(e.a ?? 0),
        target: Number(e.into ?? 0),
        mixThermal: {
          temperatureAK: Number(e.temperature_a ?? 0),
          temperatureBK: Number(e.temperature_b ?? 0),
          temperatureIntoK: Number(e.temperature_into ?? 0),
        },
      };
    case "stirred":
      return {
        kind: "swirl",
        at: now,
        magnitude: stirMag(e),
        durationMs: modelledLifetimeMs(Number(e.seconds ?? 0), 2200),
        stir: {
          rpm: Number(e.rpm ?? 0),
          seconds: Number(e.seconds ?? 0),
          barLengthM: Number(e.bar_length_m ?? 0),
          tipSpeedMS: Number(e.tip_speed_m_s ?? 0),
          resuspendedFraction: Math.max(0, Math.min(1, Number(e.resuspended_fraction ?? 0))),
          rateCoupled: Boolean(e.rate_coupled),
          solids: [],
        },
      };
    case "ground":
      // The magnitude on the log-area ramp was all there was; the grain
      // SIZE the engine ground to never reached the vessel, so grinding
      // twice drew the same specks with a different caption.
      return {
        kind: "grind",
        at: now,
        durationMs: 4600,
        magnitude: grindMag(e),
        species: String(e.species ?? ""),
        reading: Number(e.surface_area_m2 ?? 0),
        unit: "m2",
        grind: {
          species: String(e.species ?? ""),
          diameterUm: Math.max(0, Number(e.diameter_um ?? 0)),
          solidMoles: Math.max(0, Number(e.solid_moles ?? 0)),
          surfaceAreaM2: Math.max(0, Number(e.surface_area_m2 ?? 0)),
          rateCoupled: Boolean(e.rate_coupled),
        },
      };
    case "centrifuged":
      return {
        kind: "centrifuge",
        at: now,
        magnitude: centrifugeMag(e),
        durationMs: modelledLifetimeMs(Number(e.seconds ?? 0), 2200),
        centrifuge: {
          rpm: Number(e.rpm ?? 0),
          seconds: Number(e.seconds ?? 0),
          rotorRadiusM: Number(e.rotor_radius_m ?? 0),
          rcf: Number(e.rcf ?? 0),
          sampleMassG: Number(e.sample_mass_g ?? 0),
          counterbalanceG: Number(e.counterbalance_g ?? 0),
          imbalanceG: Number(e.imbalance_g ?? 0),
          fluidDensityKgM3: Number(e.fluid_density_kg_m3 ?? 0),
          dynamicViscosityPaS: Number(e.dynamic_viscosity_pa_s ?? 0),
          populations: (Array.isArray(e.separations) ? e.separations : []).map((value) => {
            const separation = value && typeof value === "object" ? value as Record<string, unknown> : {};
            return {
              species: String(separation.species ?? ""),
              particleDiameterUm: Number(separation.particle_diameter_um ?? 0),
              particleSizeAssumed: Boolean(separation.particle_size_assumed),
              particleDensityKgM3: Number(separation.particle_density_kg_m3 ?? 0),
              terminalSpeedMS: Number(separation.terminal_speed_m_s ?? 0),
              distanceM: Number(separation.distance_m ?? 0),
              separatedFraction: Math.max(0, Math.min(1, Number(separation.separated_fraction ?? 0))),
              direction: String(separation.direction ?? ""),
            };
          }),
          stateCoupled: Boolean(e.state_coupled),
        },
      };
    case "gravity_settled": {
      const populations = (Array.isArray(e.separations) ? e.separations : []).map((value) => {
        const separation = value && typeof value === "object" ? value as Record<string, unknown> : {};
        return {
          species: String(separation.species ?? ""),
          particleDiameterUm: Number(separation.particle_diameter_um ?? 0),
          terminalSpeedMS: Number(separation.terminal_speed_m_s ?? 0),
          distanceM: Number(separation.distance_m ?? 0),
          separatedFraction: Math.max(0, Math.min(1, Number(separation.separated_fraction ?? 0))),
          direction: String(separation.direction ?? ""),
        };
      });
      const seconds = Math.max(0, Number(e.seconds ?? 0));
      return {
        kind: "settle",
        at: now,
        durationMs: modelledLifetimeMs(seconds, 8000),
        magnitude: populations.reduce((strongest, population) => Math.max(strongest, population.separatedFraction), 0),
        settling: { seconds, populations },
      };
    }
    case "added":
      return {
        kind: "add",
        at: now,
        durationMs: ADDITION_MS,
        magnitude: scale(Math.log10(Math.max(1e-6, Number(e.moles ?? 0))), -4, 0),
        species: String(e.species ?? ""),
        addition: { phase: "none" },
      };
    case "material_added":
      return {
        kind: "add",
        at: now,
        durationMs: ADDITION_MS,
        // Grams, millilitres or pieces: only the order of magnitude is used.
        magnitude: scale(Math.log10(Math.max(1e-3, Number(e.total_amount ?? 0))), -2, 2),
        species: String(e.material ?? ""),
        addition: { phase: "none" },
      };
    case "transferred":
      return {
        kind: "pour",
        at: now,
        durationMs: effectWindowMs("pour"),
        magnitude: transferMag(e),
        acceptedTransferFraction:
          Number.isFinite(Number(e.fraction)) && Number(e.fraction) >= 0 && Number(e.fraction) <= 1
            ? Number(e.fraction)
            : 0,
        source: Number(e.from ?? 0),
        target: Number(e.to ?? 0),
        operation: "pour",
      };
    case "filtered":
      return {
        kind: "pour",
        at: now,
        // The session replaces this fallback with a scale derived from the
        // source vessel's actual retained-solid inventory when available.
        magnitude: 0.45,
        source: Number(e.from ?? 0),
        target: Number(e.to ?? 0),
        operation: "filter",
      };
    case "magnet_separated": {
      const attractedSpecies = Array.isArray(e.attracted) ? e.attracted.map(String) : [];
      return {
        kind: "magnet",
        at: now,
        durationMs: 3000,
        magnitude: scale(attractedSpecies.length, 0, 4),
        source: Number(e.from ?? 0),
        target: Number(e.to ?? 0),
        operation: "magnet",
        magnetic: {
          attractedSpecies,
          remainedSpecies: Array.isArray(e.remained) ? e.remained.map(String) : [],
          attracted: [],
        },
      };
    }
    case "drained":
      return {
        kind: "pour",
        at: now,
        magnitude: scale(Number(e.moles ?? 0), 0.001, 2),
        source: Number(e.from ?? 0),
        target: Number(e.to ?? 0),
        operation: "drain",
        drain: {
          solvent: String(e.solvent ?? ""),
          moles: Number(e.moles ?? 0),
        },
      };
    case "cell_voltage":
      return {
        kind: "connection",
        at: now,
        magnitude: scale(Math.abs(Number(e.volts ?? 0)), 0.05, 2.5),
        source: Number(e.anode ?? 0),
        target: Number(e.cathode ?? 0),
        operation: "cell",
      };
    case "diluted":
      return {
        kind: "swirl",
        at: now,
        magnitude: diluteMag(e),
        durationMs: 2800,
        dilution: {
          volumeL: Number(e.volume ?? 0),
          waterMoles: Number(e.moles ?? 0),
        },
      };
    case "dissolved":
      return {
        kind: "dissolve",
        at: now,
        magnitude: precipMag(e),
        species: String(e.species ?? ""),
        reading: Number(e.moles ?? 0),
        unit: "mol",
      };
    // GUI-129: the same thing, in a solvent that is not water. It had no
    // case, so a solid going into ethanol drew nothing while the identical
    // solid going into water dissolved in front of the reader — an
    // asymmetry with no reason behind it. The amount is `dissolved`
    // rather than `moles`, which is the only difference in the event.
    case "dissolved_in_solvent":
      return {
        kind: "dissolve",
        at: now,
        magnitude: precipMag({ ...e, moles: e.dissolved }),
        species: String(e.species ?? ""),
        reading: Number(e.dissolved ?? 0),
        unit: "mol",
      };
    case "plated": {
      // The magnitude was a hard-coded 1: a copper blush on a nail and a
      // nail gone orange drew the same shimmer.
      const moles = Math.max(0, Number(e.moles ?? 0));
      return {
        kind: "plate",
        at: now,
        durationMs: 4200,
        magnitude: platingThickness(moles),
        species: String(e.species ?? ""),
        reading: moles,
        unit: "mol",
        plating: { species: String(e.species ?? ""), onto: String(e.onto ?? ""), moles },
      };
    }
    case "temperature_changed": {
      if (typeof e.from !== "number" || typeof e.to !== "number"
        || !Number.isFinite(e.from) || !Number.isFinite(e.to)) return null;
      return {
        kind: e.to >= e.from ? "heat" : "cool",
        at: now,
        magnitude: thermalMag(e),
        temperatureFromK: e.from,
        temperatureK: e.to,
      };
    }
    case "energy_transferred": {
      const deliveredJ = Math.max(0, Number(e.delivered_j ?? 0));
      const heating = Boolean(e.heating);
      return {
        kind: heating ? "heat" : "cool",
        at: now,
        durationMs: 2600,
        magnitude: scale(deliveredJ, 100, 50_000),
        reading: deliveredJ,
        unit: "J",
        thermal: {
          heating,
          requestedJ: Math.max(0, Number(e.requested_j ?? 0)),
          deliveredJ,
          timeCoupled: Boolean(e.time_coupled),
        },
      };
    }
    case "heat_of_mixing": {
      const joules = Number(e.joules ?? 0);
      return {
        kind: joules >= 0 ? "heat" : "cool",
        at: now,
        magnitude: scale(Math.abs(joules), 5, 5000),
      };
    }
    case "state_changed": {
      const from = String(e.from ?? "");
      const to = String(e.to ?? "");
      const atK = Number(e.at ?? 0);
      const transition = e.kind === undefined ? undefined : String(e.kind);
      const moles = e.moles === undefined ? undefined : Number(e.moles);
      return {
        kind: phaseKind(from, to, transition),
        at: now,
        durationMs: 3200,
        // A transition that says how much moved is sized by the amount; the
        // colligative shift is the fallback for logs that carry only it.
        magnitude: moles !== undefined && moles > 0 ? vapourIntensity(moles) : phaseMag(e),
        temperatureK: atK,
        reading: moles,
        unit: moles === undefined ? undefined : "mol",
        phase: {
          species: String(e.species ?? ""),
          from,
          to,
          atK,
          shiftedByK: Number(e.shifted_by ?? 0),
          kind: transition,
          moles,
        },
      };
    }
    case "melted_in_own_water": {
      // The crystal turns to slush in the water it held: a melt, sized by
      // the water set free.
      const atK = Number(e.at ?? 0);
      const waterMoles = Math.max(0, Number(e.water ?? 0));
      return {
        kind: "melt",
        at: now,
        durationMs: 3200,
        magnitude: vapourIntensity(waterMoles),
        temperatureK: atK,
        reading: waterMoles,
        unit: "mol",
        phase: {
          species: String(e.hydrate ?? ""),
          from: "solid",
          to: "liquid",
          atK,
          shiftedByK: 0,
          kind: "melting",
          moles: Math.max(0, Number(e.formula_units ?? 0)),
        },
      };
    }
    case "boiling_point_routed": {
      // Emitted only when the boil did NOT use the normal boiling point —
      // a partial vacuum, a pressurised vessel, a salted solvent. It names
      // the plateau, so it draws the same rolling boil `state_changed` does.
      const atK = Number(e.boiling ?? 0);
      return {
        kind: "boil",
        at: now,
        durationMs: 3200,
        magnitude: phaseMag(e),
        temperatureK: atK,
        phase: {
          species: String(e.species ?? ""),
          from: "liquid",
          to: "gas",
          atK,
          shiftedByK: Number(e.shifted_by ?? 0),
          pressureKpa: Number(e.pressure_kpa ?? 0),
          route: String(e.route ?? ""),
          model: String(e.model ?? ""),
        },
      };
    }
    case "burst":
      return {
        kind: "burst",
        at: now,
        magnitude: scale(Number(e.at_pa ?? 0) / Math.max(1, Number(e.rating_pa ?? 1)), 1, 2),
      };
    case "container_broken": {
      const destination = spillDestination(e.destination);
      return {
        kind: "break",
        at: now,
        durationMs: 5000,
        magnitude: scale(Number(e.impulse_ns ?? e.impulse ?? 1), 0.25, 8),
        source: Number(e.vessel ?? 0),
        spill: { ...destination, fraction: 1 },
      };
    }
    case "spill_created": {
      const fraction = Math.max(0, Math.min(1, Number(e.fraction ?? 0)));
      const destination = spillDestination(e.destination);
      return {
        kind: "spill",
        at: now,
        durationMs: 5000,
        magnitude: scale(fraction, 0.02, 1),
        acceptedTransferFraction: fraction,
        source: Number(e.source ?? e.from ?? 0),
        spill: { ...destination, fraction },
      };
    }
    case "ignited":
    case "flame_test": {
      const [mag, colour] = flameMag(e);
      const energyJ = kind === "ignited" && e.energy_j !== undefined ? Number(e.energy_j) : undefined;
      return {
        kind: kind === "flame_test" ? "flame_test" : "ignite",
        at: now,
        magnitude: mag,
        flameColour: colour,
        // The flame's size already followed this; carrying it makes the
        // driving number readable from the DOM rather than only inferable.
        ...(energyJ === undefined ? {} : { reading: energyJ, unit: "J" }),
      };
    }
    case "gas_tested":
      return {
        kind: "gas_test",
        at: now,
        durationMs: 4500,
        magnitude: Boolean(e.positive) ? .85 : .25,
        gasTest: {
          test: String(e.test ?? ""),
          positive: Boolean(e.positive),
          notes: String(e.notes ?? ""),
        },
      };
    case "smelled": {
      const notes = (Array.isArray(e.notes) ? e.notes : []).flatMap((entry) =>
        Array.isArray(entry) && entry.length >= 2
          ? [{ species: String(entry[0]), description: String(entry[1]) }]
          : [],
      );
      return {
        kind: "waft",
        at: now,
        durationMs: 4200,
        magnitude: Math.max(.2, Math.min(1, notes.length / 3)),
        waft: { notes },
      };
    }
    case "vessel_sealed": {
      // The engine names the headspace it just trapped, so the lid can sit
      // where the gas actually is instead of at a fixed y.
      const volumeL = Math.max(0, Number(e.headspace_volume ?? 0));
      return {
        kind: "seal",
        at: now,
        durationMs: 4000,
        magnitude: scale(volumeL, 0.005, 0.5),
        headspace: {
          volumeL,
          moles: Math.max(0, Number(e.trapped_air ?? 0)),
          source: "engine",
        },
      };
    }
    case "vessel_pressure_controlled": {
      const pressurePa = Number(e.pressure ?? 0);
      return {
        kind: "regulate",
        at: now,
        durationMs: 4500,
        magnitude: scale(pressurePa, 100_000, 500_000),
        pressureControl: {
          pressurePa,
          initialVolumeL: Number(e.initial_volume ?? 0),
          trappedGasMoles: Number(e.trapped_gas ?? 0),
        },
      };
    }
    case "vessel_swept": {
      const pressurePa = Number(e.pressure ?? 0);
      return {
        kind: "sweep",
        at: now,
        durationMs: 3800,
        magnitude: scale(pressurePa, 50_000, 500_000),
        sweep: { pressurePa },
      };
    }
    case "irradiated": {
      const irradianceWM2 = Math.max(0, Number(e.irradiance_w_m2 ?? 0));
      return {
        kind: "irradiate",
        at: now,
        durationMs: 4200,
        magnitude: scale(irradianceWM2, 0.1, 100),
        irradiation: {
          wavelengthNm: Number(e.wavelength_nm ?? 0),
          irradianceWM2,
          photolysisCoupled: Boolean(e.photolysis_coupled),
        },
      };
    }
    case "emulsion_changed": {
      // GUI-099 ANIM-3: `SceneVessel.emulsion` was read by no component in
      // the app, so shaking oil into water changed nothing on screen.
      const toDispersedFraction = Math.max(0, Math.min(1, Number(e.to_dispersed_fraction ?? 0)));
      const halfLifeSeconds = Math.max(0, Number(e.half_life_seconds ?? 0));
      return {
        kind: "emulsify",
        at: now,
        // The dispersion is visible for as long as it survives: the engine's
        // own half-life, clamped to a watchable window.
        durationMs: modelledLifetimeMs(halfLifeSeconds, 9000),
        magnitude: scale(toDispersedFraction, 0.02, 1),
        reading: toDispersedFraction,
        unit: "fraction",
        emulsion: {
          material: String(e.material ?? ""),
          fromDispersedFraction: Math.max(0, Math.min(1, Number(e.from_dispersed_fraction ?? 0))),
          toDispersedFraction,
          dispersedVolumeL: Math.max(0, Number(e.dispersed_volume_l ?? 0)),
          halfLifeSeconds,
        },
      };
    }
    case "fermented": {
      const carbonDioxideMoles = Math.max(0, Number(e.carbon_dioxide_moles ?? 0));
      const seconds = Math.max(0, Number(e.seconds ?? 0));
      const molesPerSecond = seconds > 0 ? carbonDioxideMoles / seconds : 0;
      return {
        kind: "ferment",
        at: now,
        // Hours of bench time compressed to a watchable window; the TEMPO
        // stays honest because it comes from the rate, not from this.
        durationMs: modelledLifetimeMs(seconds, 12_000),
        magnitude: gasMag({ moles: carbonDioxideMoles }),
        reading: carbonDioxideMoles,
        unit: "mol",
        fermentation: {
          sucroseMoles: Math.max(0, Number(e.sucrose_moles ?? 0)),
          ethanolMoles: Math.max(0, Number(e.ethanol_moles ?? 0)),
          carbonDioxideMoles,
          activeYeastGrams: Math.max(0, Number(e.active_yeast_grams ?? 0)),
          seconds,
          molesPerSecond,
        },
      };
    }
    case "uv_attenuated": {
      const transmittedFraction = Math.max(0, Math.min(1, Number(e.transmitted_fraction ?? 1)));
      return {
        kind: "uv",
        at: now,
        durationMs: 4600,
        // The magnitude is how much was STOPPED: a sunscreen that works
        // draws a strong effect, not a faint one.
        magnitude: 1 - transmittedFraction,
        reading: transmittedFraction,
        unit: "fraction",
        uv: {
          material: String(e.material ?? ""),
          wavelengthNm: Number(e.wavelength_nm ?? 0),
          band: String(e.band ?? ""),
          transmittedFraction,
          mechanism: String(e.mechanism ?? ""),
        },
      };
    }
    default:
      return null;
  }
}

function spillDestination(value: unknown): Pick<SpillRun, "surface" | "location"> {
  const destination = value && typeof value === "object"
    ? value as Record<string, unknown>
    : {};
  const surface = String(destination.surface ?? "bench");
  const location = String(destination.zone ?? destination.tray ?? "unknown");
  return { surface, location };
}

/**
 * Vessel ID from an event — events use `vessel`, `from`, or `into`.
 */
export function vesselOf(e: EngineEvent): number {
  return Number(e.vessel ?? e.from ?? e.into ?? e.anode ?? e.positive ?? 0);
}
