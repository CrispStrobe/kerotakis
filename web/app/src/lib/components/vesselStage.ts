/**
 * Pure stage calculations extracted from `Vessel.svelte`:
 * standing/reconstructed headspace volume and FX layer plan assembly.
 */
import type { SceneVessel } from "../host/EngineHost";
import type { glassFor } from "../glassware";

type GlassGeometry = ReturnType<typeof glassFor>;
import type { DepositParticles, Effect } from "../magnitudes";
import { bubblePeriodS, compressedVolumeL, headspaceVolumeL } from "../magnitudes";
import type { FoamHistory } from "../foamPulse";
import { profileFor } from "../fx/glassProfile";
import {
  flamePlan,
  foamTarget,
  gasSource,
  grainFall,
  parseColour,
  type FxPlan,
} from "../fx/fxPlan";
import { scatter, unitRgb as unit } from "./vesselHelpers";

export interface VesselHeadspace {
  volumeL: number;
  moles: number;
  pressurePa: number;
  source: "scene" | "ideal-gas" | "engine" | "boyle" | "geometry";
}

export function computeVesselHeadspace(
  vessel: Pick<
    SceneVessel,
    "pressure_pa" | "headspace_volume_l" | "headspace_moles" | "temperature_k" | "boundary"
  >,
  freeVolumeL: number,
  pressureControlEffect: Effect | undefined,
  sealEffect: Effect | undefined,
): VesselHeadspace {
  const control = pressureControlEffect?.pressureControl;
  const pressurePa = vessel.pressure_pa > 0 ? vessel.pressure_pa : (control?.pressurePa ?? 0);
  // GUI-099 scene numbers: the engine's own standing headspace, where it
  // owns the gas. Everything below this is the reconstruction it replaces
  // — correct for an ideal gas at the moment of the event, and stale as
  // soon as anything else changed the headspace — kept for older logs.
  const scene = vessel.headspace_volume_l;
  if (scene !== undefined && scene > 0) {
    return { volumeL: scene, moles: vessel.headspace_moles ?? 0, pressurePa, source: "scene" };
  }
  if (control && control.trappedGasMoles > 0 && pressurePa > 0) {
    const volumeL = headspaceVolumeL(control.trappedGasMoles, vessel.temperature_k, pressurePa);
    if (volumeL > 0) {
      return { volumeL, moles: control.trappedGasMoles, pressurePa, source: "ideal-gas" };
    }
  }
  const sealed = sealEffect?.headspace;
  if (sealed && sealed.volumeL > 0) {
    return { volumeL: sealed.volumeL, moles: sealed.moles, pressurePa, source: "engine" };
  }
  if (vessel.boundary !== "open" && pressurePa > 0) {
    return {
      volumeL: compressedVolumeL(freeVolumeL, pressurePa),
      moles: 0,
      pressurePa,
      source: "boyle",
    };
  }
  return { volumeL: freeVolumeL, moles: 0, pressurePa, source: "geometry" };
}

export interface VesselFxPlanInput {
  vessel: SceneVessel;
  geom: GlassGeometry;
  bottomY: number;
  liquidH: number;
  solidH: number;
  foamH: number;
  foamStartHeight: number;
  foamColour: [number, number, number];
  topLayerSrgb: [number, number, number] | undefined;
  sealed: boolean;
  boiling: boolean;
  burning: boolean;
  ignitionFallbackVisible: boolean;
  latestFlameColour: string | undefined;
  plume: FxPlan["vapour"];
  vapourMag: number;
  ventActive: boolean;
  ventStrength: number;
  igniteStrength: number;
  electrolysisActive: boolean;
  historyOfHead: FoamHistory | null;
  foamEffect: Effect | undefined;
  gasRelease: Effect | undefined;
  fermentEffect: Effect | undefined;
  precipitateEffect: Effect | undefined;
  precipitateGrains: DepositParticles;
  dissolveEffect: Effect | undefined;
  dissolveGrains: DepositParticles;
  burstEffect: Effect | undefined;
}

export function vesselGrainColour(vessel: SceneVessel, effect: Effect): string | undefined {
  const made = vessel.solids.find((solid) => solid.species === effect.species)?.srgb;
  return effect.solid?.colour ?? (made ? `rgb(${made.join(",")})` : undefined);
}

export function buildVesselFxPlan(input: VesselFxPlanInput): FxPlan {
  const { vessel, geom, bottomY, liquidH, solidH, foamH, foamStartHeight, foamColour, sealed } =
    input;
  const glass = profileFor(geom);
  const surfaceY = bottomY - liquidH;
  const wet = liquidH > 0;
  const rate = input.gasRelease?.gasProduction?.molesPerSecond;
  const pulse = input.foamEffect?.foamPulse;
  const head = vessel.foam
    ? foamTarget(
        {
          volumeLiters: vessel.foam.volume_liters,
          overflowLiters: vessel.foam.overflow_liters,
          srgb: foamColour,
          liquidLiters: vessel.liquid?.volume_l ?? 0,
          halfLifeSeconds: input.historyOfHead?.halfLifeS,
          ageSeconds: Math.max(
            0,
            vessel.elapsed_s - (input.historyOfHead?.bornS ?? vessel.elapsed_s),
          ),
          covered: sealed,
          // A restored scene has inventory but no incoming flux. Older
          // foam effects without a pulse represent a single fresh head.
          addedLiters: pulse?.addedLiters ?? (input.foamEffect ? vessel.foam.overflow_liters : 0),
          gasMs: pulse ? pulse.gasMs : input.gasRelease?.durationMs,
          productionSeconds: pulse
            ? pulse.productionSeconds
            : rate && rate > 0
              ? (input.gasRelease?.reading ?? 0) / rate
              : undefined,
        },
        geom,
        glass,
        surfaceY,
      )
    : null;
  const gas: FxPlan["gas"] = [];
  // The electrodes draw their own bubbles, each at its pole.
  if (wet && !input.electrolysisActive && (vessel.bubbling || input.ventActive)) {
    const strength = input.ventStrength;
    gas.push(
      gasSource("fizz", strength, rate === undefined ? 2.4 - strength * 1.2 : bubblePeriodS(rate)),
    );
  }
  if (wet && input.boiling) {
    gas.push(gasSource("boil", input.vapourMag, Math.max(0.5, 1.5 - input.vapourMag * 0.95)));
  }
  if (wet && input.fermentEffect?.fermentation) {
    gas.push(
      gasSource(
        "ferment",
        input.fermentEffect.magnitude,
        bubblePeriodS(input.fermentEffect.fermentation.molesPerSecond),
      ),
    );
  }
  const grains: FxPlan["grains"] = [];
  if (wet && input.precipitateEffect && input.precipitateGrains.count > 0) {
    grains.push(
      grainFall(
        input.precipitateEffect.at,
        input.precipitateGrains,
        parseColour(vesselGrainColour(vessel, input.precipitateEffect), [0.93, 0.95, 0.97]),
        false,
      ),
    );
  }
  if (wet && input.dissolveEffect && input.dissolveGrains.count > 0) {
    grains.push(
      grainFall(
        input.dissolveEffect.at + 0.5,
        input.dissolveGrains,
        parseColour(vesselGrainColour(vessel, input.dissolveEffect), [0.93, 0.95, 0.97]),
        true,
      ),
    );
  }
  return {
    surfaceY,
    floorY: bottomY,
    depositY: bottomY - solidH,
    liquidColour: unit(input.topLayerSrgb ?? [226, 238, 245]),
    foam: head
      ? {
          ...head,
          tint: unit(foamColour),
          replay: input.foamEffect?.foamReplay ?? pulse?.restart,
          pulseId: pulse?.id,
          startHeight: input.foamEffect ? foamStartHeight : foamH,
        }
      : null,
    gas,
    // A lid keeps its vapour; the sealed vessel's own marks say so.
    covered: sealed,
    vapour: input.plume,
    grains,
    flame:
      input.burning && input.ignitionFallbackVisible
        ? flamePlan(
            input.igniteStrength,
            parseColour(input.latestFlameColour, [1, 0.549, 0]),
            scatter(vessel.id),
            glass,
            solidH > 0 && !wet ? bottomY - solidH : surfaceY,
          )
        : null,
    burst: input.burstEffect
      ? { at: input.burstEffect.at, magnitude: input.burstEffect.magnitude }
      : null,
  };
}
