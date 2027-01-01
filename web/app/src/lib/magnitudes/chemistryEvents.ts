/**
 * Visual effect mappings for gas, headspace, reaction, combustion, hydration,
 * foam, and surface-chemistry engine events.
 */
import {
  EFFECT_WINDOW_MS,
  effectWindowMs,
  GAS_REPORT_PAIR_MS,
  type DidNotIgniteReason,
  type Effect,
  type EngineEvent,
  type ExtractionSolute,
} from "./types";
import {
  activityIntensity,
  adsorptionDarkening,
  autoignitionApproach,
  decayTicks,
  exothermGlow,
  flameGutter,
  gasMag,
  gelStep,
  modelledLifetimeMs,
  osmoticSwell,
  reactionExtent,
  scale,
  shearResistance,
  supersaturationHaze,
  unlitSmoke,
  vapourIntensity,
} from "./scaling";

export function chemistryEffectFromEvent(
  e: EngineEvent,
  kind: string,
  now: number,
): Effect | null {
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
    default:
      return null;
  }
}
