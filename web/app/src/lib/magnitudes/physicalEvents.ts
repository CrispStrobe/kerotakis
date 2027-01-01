/**
 * Visual effect mappings for phase-change, separation, mechanical, thermal,
 * electrochemical, vessel-boundary, and optical engine events.
 */
import {
  ADDITION_MS,
  EFFECT_WINDOW_MS,
  effectWindowMs,
  INSTRUMENT_READING_MS,
  type CentrifugePopulation,
  type ChromatographyBand,
  type Effect,
  type ElectrodeGas,
  type EngineEvent,
  type FilterResidue,
  type MagneticSolid,
  type SettlingPopulation,
  type SolidYield,
  type SpillRun,
  type StirredSolid,
} from "./types";
import {
  centrifugeMag,
  diluteMag,
  electroMag,
  flameCss,
  flameMag,
  gasMag,
  grindMag,
  mixMag,
  modelledLifetimeMs,
  phaseKind,
  phaseMag,
  platingThickness,
  precipMag,
  scale,
  steamMag,
  stirMag,
  thermalMag,
  transferMag,
  vapourIntensity,
} from "./scaling";

export function physicalEffectFromEvent(
  e: EngineEvent,
  kind: string,
  now: number,
): Effect | null {
  switch (kind) {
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

