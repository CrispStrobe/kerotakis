<script lang="ts">
  import { typesetFormula } from "../formula";
  import type { SceneVessel } from "../host/EngineHost";
  import { KINDS, solidBed, settledSolidVolume as solidVolume, fillHeight, graduationTicks, electrodeLayout } from "../glassware";
  import { footingY } from "../benchFooting";
  import LiquidFx from "./LiquidFx.svelte";
  import type { PourRun, Waterline } from "../fx/liquidMotion";
  import { cloudColour } from "../fx/liquidState";
  import { emulsionProgress } from "../emulsionMotion";
  import type { Effect } from "../magnitudes";
  import {
    FALLBACK_MOLAR_VOLUME_L,
    INSTRUMENT_READING_MS,
    NORMAL_BOILING_K,
    bubblePeriodS,
    effervescenceStrength,
    liquidGasEffect,
    compressedVolumeL,
    condensationFilm,
    vapourIntensity,
    activityIntensity,
    adsorptionDarkening,
    autoignitionApproach,
    unlitSmoke,
    bubbleRideLift,
    consumptionRemainder,
    corrosionBloom,
    decayTicks,
    depositParticles,
    electrodePairBubbles,
    headspaceVolumeL,
    incandescence,
    flameGutter,
    grindGrains,
    mixThermalBands,
    neutralisationMarks,
    osmoticSwell,
    partitionTint,
    soluteSplit,
    substrateClearing,
    sweepPeriodS,
    foamSpillScale,
    effectWindowMs,
    STIR_READOUT_MS,
    VENT_WISP_MS } from "../magnitudes";
  import { gasTestLabel } from "../gasTests";
  import { i18n, t } from "../i18n.svelte";
  import DeployedApparatus from "./DeployedApparatus.svelte";
  import ApparatusAssembly from "./ApparatusAssembly.svelte";
  import { APPARATUS } from "../apparatus";
  import { drawnOnStage } from "../apparatusAssembly";
  import { engineText } from "../engineText";
  import { liveIgnitionEffect } from "../ignitionPresentation";
  import type { WebGpuEnvironmentSnapshot } from "../webGpuLifecycle";
  import IgnitionFlameCanvas from "./IgnitionFlameCanvas.svelte";
  import type { WebGpuMetricsRegistry } from "../webGpuMetricsRegistry";
  import VesselFx from "./VesselFx.svelte";
  import { profileFor, WALL_THICKNESS } from "../fx/glassProfile";
  import { flamePlan, foamTarget, gasSource, grainFall, parseColour, vapourPlan, type FxPlan, type Rgb } from "../fx/fxPlan";
  import { enzymeReadouts } from "../persistentReadouts";
  import { corrosionReadouts } from "../corrosionReadouts";
  import { adsorptionReadouts } from "../adsorptionReadouts";
  import { partitionReadouts } from "../partitionReadouts";
  import ToolIcon from "./ToolIcon.svelte";
  import Effervescence from "./Effervescence.svelte";

  let {
    vessel,
    register,
    selected = false,
    onselect,
    onmicroscope,
    ondropspecies,
    effects: arriving = [],
    titrationPlayback = null,
    onreadings,
    readingsOpen = false,
    pourOut = [],
    pourIn = [],
    transferTarget = false,
    deployedTool = null,
    linkedTool = null,
    apparatusWorking = false,
    apparatusValues = {},
    gpuIgnition = null,
    gpuMetricsRegistry = null,
    roomy = false,
    crowded = false,
  }: {
    vessel: SceneVessel;
    register: string;
    selected?: boolean;
    onselect?: (id: number) => void;
    onmicroscope?: (id: number, species: string) => void;
    ondropspecies?: (id: number, payload: { key: string; phase: string }) => void;
    effects?: Effect[];
    titrationPlayback?: { vessel: number; delivered: number; total: number } | null;
    onreadings?: (id: number) => void;
    readingsOpen?: boolean;
    /** GUI-137: the pours this glass is being emptied by, and those that are
     * filling it. The bench owns them; here they only time the picture. */
    pourOut?: PourRun[];
    pourIn?: PourRun[];
    transferTarget?: boolean;
    deployedTool?: string | null;
    /** A freestanding workstation associated with this sample. It contributes
     * target/status UI but is deliberately not drawn inside the vessel. */
    linkedTool?: string | null;
    apparatusWorking?: boolean;
    apparatusValues?: Record<string, number | string>;
    gpuIgnition?: WebGpuEnvironmentSnapshot | null;
    gpuMetricsRegistry?: WebGpuMetricsRegistry | null;
    /**
     * GUI-094: this is the only vessel on the bench, so it may have the
     * room. See the width rule on the `<svg>` below for what that buys and
     * what it costs.
     */
    roomy?: boolean;
    /** Two rows of glass: smaller, and bound to the height that has to hold both. */
    crowded?: boolean;
  } = $props();

  // Transient effects: young enough that their animation is still running.
  const now = () => Date.now();
  // `Date.now()` is not reactive. While effects exist, advance one lightweight
  // clock so finite visual windows really end even if no other bench state
  // changes at that instant. This also keeps textual apparatus state honest.
  let effectClock = $state(Date.now());
  /** GUI-137: what the liquid layer is doing, and when each pour landed. */
  let liquidPhase = $state<{ live: boolean; aloft: boolean; landed: string[] }>({ live: false, aloft: false, landed: [] });
  const waterline: Waterline = { y: null };
  let landings = $state.raw<Record<string, number>>({});
  const awaitingPour = $derived(pourIn.some((run) => landings[run.id] === undefined));
  /**
   * What a mixture does, it does once it is mixed. The effects that came with
   * a pour are kept back until the stream arrives and then run their full
   * time, however long the glass stood in line.
   */
  const kept = new Map<Effect, { run: string; shown: Effect | null }>();
  let keptSpent = $state(0);
  const effects = $derived.by((): Effect[] => {
    void keptSpent;
    const list: Effect[] = [];
    for (const effect of arriving) {
      if (kept.has(effect)) continue;
      const run = effect.operation === "pour" ? undefined : pourIn.find((candidate) => Math.abs(effect.at - candidate.at) < 60);
      if (run) kept.set(effect, { run: run.id, shown: null });
      else list.push(effect);
    }
    for (const [effect, entry] of kept) {
      const at = landings[entry.run];
      if (at === undefined) {
        // Its bench was cleared before the stream arrived.
        if (!pourIn.some((run) => run.id === entry.run)) kept.delete(effect);
        continue;
      }
      entry.shown ??= { ...effect, at };
      if (effectAlive(entry.shown, 4000)) list.push(entry.shown);
      else if (!arriving.includes(effect)) kept.delete(effect);
    }
    return list;
  });
  $effect(() => {
    if (effects.length === 0) return;
    effectClock = Date.now();
    const timer = setInterval(() => {
      effectClock = Date.now();
      if ([...kept.values()].some(({ shown }) => shown && !effectAlive(shown, 4000))) keptSpent += 1;
    }, 100);
    return () => clearInterval(timer);
  });
  const effectAlive = (effect: Effect, fallbackMs: number, at = now()) =>
    at - effect.at < (effect.durationMs ?? fallbackMs);
  const active = (kind: string, withinMs: number) =>
    effects.some((e) => e.kind === kind && effectAlive(e, withinMs, effectClock));
  // GUI-059: magnitude of the most recent active effect of a given kind.
  const mag = (kind: string, withinMs: number) => {
    const n = effectClock;
    const recent = effects.filter((e) => e.kind === kind && effectAlive(e, withinMs, n));
    return recent.length > 0 ? (recent[recent.length - 1]!.magnitude ?? 1) : 0;
  };
  const latestEffect = (kind: string, withinMs: number) => {
    const recent = effects.filter((effect) => effect.kind === kind && effectAlive(effect, withinMs, effectClock));
    return recent.length > 0 ? recent[recent.length - 1] : undefined;
  };
  // Instruments stay up for INSTRUMENT_READING_MS — the same value the
  // session stamps on the effect, so the drawing window and the effect's
  // lifetime cannot disagree. At 2500 ms the reading was gone before it
  // could be read.
  const thermometerEffect = $derived(latestEffect("thermometer", INSTRUMENT_READING_MS));
  const phProbeEffect = $derived(latestEffect("ph_probe", INSTRUMENT_READING_MS));
  const balanceEffect = $derived(latestEffect("balance", INSTRUMENT_READING_MS));
  const pressureEffect = $derived(latestEffect("pressure_gauge", INSTRUMENT_READING_MS));
  const volumeEffect = $derived(latestEffect("volume_meter", INSTRUMENT_READING_MS));
  const conductivityEffect = $derived(latestEffect("conductivity_meter", INSTRUMENT_READING_MS));
  const uvvisEffect = $derived(latestEffect("uvvis", INSTRUMENT_READING_MS));
  const calorimeterEffect = $derived(latestEffect("calorimeter", INSTRUMENT_READING_MS));
  const chromatographEffect = $derived(latestEffect("chromatograph", effectWindowMs("chromatograph")));
  const inspectionEffect = $derived(latestEffect("inspect", effectWindowMs("inspect")));
  const geigerEffect = $derived(latestEffect("geiger_counter", INSTRUMENT_READING_MS));
  const flameTestEffect = $derived(latestEffect("flame_test", effectWindowMs("flame_test")));
  const ignitionEffect = $derived(liveIgnitionEffect(effects, effectClock));
  const settlingEffect = $derived(latestEffect("settle", effectWindowMs("settle")));
  const stirEffect = $derived.by(() => {
    const effect = latestEffect("swirl", STIR_READOUT_MS);
    return effect?.stir ? effect : undefined;
  });
  const gasTestEffect = $derived(latestEffect("gas_test", effectWindowMs("gas_test")));
  const ventEffect = $derived(latestEffect("vent", effectWindowMs("vent")));
  const gasRelease = $derived(liquidGasEffect(effects, effectClock));
  const emulsifyEffect = $derived(latestEffect("emulsify", effectWindowMs("emulsify")));
  // GUI-116: every `withinMs` here is a FALLBACK — `effectAlive` uses
  // `effect.durationMs ?? withinMs`, and `magnitudes.ts` puts a bounded,
  // model-derived duration on the effects whose engine event carries one
  // (foam's half-life, a produced gas's rate, a reaction's seconds, a
  // settling's, a stir's, an electrolysis's, an emulsion's, a ferment's).
  // The constants below govern the kinds that honestly have nothing to
  // ride on, and those are the majority.
  const foamEffect = $derived(latestEffect("foam", effectWindowMs("foam")));
  /** GUI-131: what heat did to a polymer object, and whether it comes back. */
  const polymerEffect = $derived(latestEffect("polymer", effectWindowMs("polymer")));
  const waftEffect = $derived(latestEffect("waft", effectWindowMs("waft")));
  const pressureControlEffect = $derived(latestEffect("regulate", effectWindowMs("regulate")));
  const sweepEffect = $derived(latestEffect("sweep", effectWindowMs("sweep")));
  const irradiationEffect = $derived(latestEffect("irradiate", effectWindowMs("irradiate")));
  const electrolysisEffect = $derived(latestEffect("electrolyse", effectWindowMs("electrolyse")));
  const visibleTool = $derived(electrolysisEffect ? "electrolyse" : deployedTool);
  const thermalEnergy = $derived(
    effects.filter((effect) => effect.thermal && effectAlive(effect, 2600, effectClock)).at(-1),
  );
  const thermalEffect = $derived(
    thermalEnergy?.thermal?.heating === (deployedTool !== "cool") ? thermalEnergy : undefined,
  );
  const temperatureMotion = $derived.by(() => {
    const change = effects.filter((effect) => effect.temperatureFromK !== undefined && effect.temperatureK !== undefined
      && effectAlive(effect, effectWindowMs(effect.kind), effectClock)).at(-1);
    if (change?.temperatureFromK === undefined || change.temperatureK === undefined) return null;
    const delta = change.temperatureK - change.temperatureFromK;
    if (Math.abs(delta) < .1) return null;
    return { at: change.at, from: change.temperatureFromK, to: change.temperatureK, delta, magnitude: change.magnitude };
  });
  const latestFlameColour = $derived(ignitionEffect?.flameColour);

  /**
   * The instrument's reading, in the page's own type.
   *
   * The drawn instruments live inside a 100-unit viewBox that a phone gives
   * 64 px (`clamp(64px, 14vw, …)`), so their 4.5-unit screen type lands at
   * under 3 real pixels — the owner's "too tiny", and not fixable by making
   * the SVG type bigger, because at that scale a legible number would be a
   * sixth of the vessel. The drawing stays: it is what makes the probe look
   * like it is IN the liquid. The NUMBER it shows is repeated here as HTML,
   * where 24 px of glyph and 15 px of value are 24 px and 15 px at every
   * width.
   *
   * GUI-116 re-measured that premise after #689 and it now holds only
   * half the time. A lone vessel with the bench to itself is 257 px wide,
   * so its 4.5-unit type is 11.6 real pixels — legible. The moment a
   * second vessel arrives the clamp drops back to 150 px and the same
   * glyph is 6.8 px, and on a phone it is the original 2.9. The badge
   * stays because the small case is the one it was built for, and
   * because two sizes of the same number would be worse than one.
   *
   * Nothing else in this drawing needed retuning at the larger size:
   * every stroke width, radius, particle count and font-size in here is
   * in the units of a fixed `0 0 100 140` viewBox, so 2.6x scales all of
   * them together and the composition inside the picture is by
   * definition unchanged. The only lengths that do not scale with the
   * SVG are the HTML chrome around it — this badge and `.drop-ready`,
   * both in rem — and they are meant not to.
   *
   * The newest live instrument wins, so measuring pH after temperature
   * replaces the reading rather than stacking a second badge under it.
   *
   * The glyphs are the ones `instruments.ts` already gives these tools, so
   * the badge and the tray call the same instrument the same thing — with
   * ONE deliberate exception: the tray's pressure glyph is "bar" and this
   * badge prints kPa, and a badge reading "bar 101,3 kPa" names two units
   * for one number. Where a glyph IS the unit ("mL", "kJ") the unit is not
   * printed twice.
   */
  type InstrumentReadout = {
    effect: Effect;
    kind: string;
    glyph: string;
    digits: number;
    unit: string;
    value: number | undefined;
  };
  const instrumentReadout = $derived.by(() => {
    const candidates: (InstrumentReadout | undefined)[] = [
      thermometerEffect === undefined ? undefined
        : { effect: thermometerEffect, kind: "thermometer", glyph: "🌡", digits: 1, unit: "°C", value: thermometerEffect.reading ?? tempC },
      phProbeEffect === undefined ? undefined
        : { effect: phProbeEffect, kind: "ph_probe", glyph: "pH", digits: 2, unit: "", value: phProbeEffect.reading ?? phReading },
      balanceEffect === undefined ? undefined
        : { effect: balanceEffect, kind: "balance", glyph: "⚖", digits: 2, unit: "g", value: balanceEffect.reading ?? vessel.mass_g },
      pressureEffect === undefined ? undefined
        : { effect: pressureEffect, kind: "pressure_gauge", glyph: "◎", digits: 1, unit: "kPa", value: pressureEffect.reading ?? vessel.pressure_pa / 1000 },
      volumeEffect === undefined ? undefined
        : { effect: volumeEffect, kind: "volume_meter", glyph: "mL", digits: 1, unit: "mL", value: volumeEffect.reading ?? 0 },
      conductivityEffect === undefined ? undefined
        : { effect: conductivityEffect, kind: "conductivity_meter", glyph: "⚡", digits: 1, unit: "µS/cm", value: conductivityEffect.reading ?? 0 },
      calorimeterEffect === undefined ? undefined
        : { effect: calorimeterEffect, kind: "calorimeter", glyph: "kJ", digits: 2, unit: "kJ", value: calorimeterEffect.reading ?? 0 },
      uvvisEffect === undefined ? undefined
        : { effect: uvvisEffect, kind: "uvvis", glyph: "λ", digits: 3, unit: "AU", value: uvvisEffect.reading ?? 0 },
      geigerEffect === undefined ? undefined
        : { effect: geigerEffect, kind: "geiger_counter", glyph: "Bq", digits: 2, unit: "Bq", value: geigerEffect.reading ?? 0 },
    ];
    let newest: (InstrumentReadout & { value: number }) | undefined;
    for (const candidate of candidates) {
      if (!candidate || candidate.value === undefined) continue;
      const live = { ...candidate, value: candidate.value };
      if (!newest || live.effect.at >= newest.effect.at) newest = live;
    }
    return newest;
  });

  function surfaceParticleX(index: number, count: number, cleared: number): number {
    const gap = Math.max(0, Math.min(0.94, cleared));
    if (gap < 0.001) return INNER_X + ((index + 0.5) / count) * INNER_W;
    const right = index % 2 === 1;
    const rank = Math.floor(index / 2);
    const perSide = Math.ceil(count / 2);
    const bandWidth = INNER_W * (1 - gap) / 2;
    const offset = ((rank + 0.5) / perSide) * bandWidth;
    return right ? INNER_X + INNER_W - offset : INNER_X + offset;
  }

  function surfaceColourX(index: number, count: number, spread: number): number {
    const centreOffset = (index - (count - 1) / 2) * 3.2;
    const direction = index % 2 === 0 ? -1 : 1;
    return 50 + centreOffset + direction * Math.max(0, Math.min(1, spread)) * (22 + (index % 3) * 4);
  }

  let dropReady = $state(false);
  /** A just-landed drop ripples once — pouring is an action, not a teleport. */
  let splashedAt = $state(0);

  function ondrop(e: DragEvent) {
    dropReady = false;
    const raw = e.dataTransfer?.getData("application/x-kero-species");
    if (!raw) return;
    e.preventDefault();
    try {
      ondropspecies?.(vessel.id, JSON.parse(raw));
      splashedAt = now();
    } catch {
      // A malformed drag payload is simply not a drop.
    }
  }

  const geom = $derived(KINDS[vessel.label] ?? KINDS.beaker!);
  /** GUI-114: where this stack touches the bench top. Bare glass stands on
   * its own base; a hotplate, stirrer, bath or burner stands on the bench
   * and carries the glass, so the contact moves down to the appliance. */
  const FOOTING_Y = $derived(footingY(geom.by, deployedTool));
  const INNER_X = $derived(geom.ix);
  const INNER_W = $derived(geom.iw);
  const BOTTOM_Y = $derived(geom.by);
  const FULL_AT_L = $derived(geom.fullAtL);
  const FULL_H = $derived(geom.fh);

  const liquidH = $derived(
    vessel.liquid ? fillHeight(geom, vessel.liquid.volume_l) : 0,
  );
  const electrodes = $derived(electrodeLayout(geom, liquidH));
  const foamH = $derived.by(() => {
    if (!vessel.foam || vessel.foam.volume_liters <= 0) return 0;
    const heightToRim = Math.max(0, BOTTOM_Y - liquidH - geom.rimY);
    if (vessel.foam.overflow_liters > 0) return heightToRim;
    const liquidVolume = vessel.liquid?.volume_l ?? 0;
    const combined = fillHeight(
      geom,
      Math.min(FULL_AT_L, liquidVolume + vessel.foam.volume_liters),
      0,
    );
    // The usual fill drawing reserves freeboard for a clear meniscus.
    // Use it as the modeled foam approaches capacity; a spill starts at the rim.
    const freeboard = BOTTOM_Y - FULL_H - geom.rimY;
    const foamShare = Math.min(1, vessel.foam.volume_liters / Math.max(1e-9, FULL_AT_L - liquidVolume));
    const levelIncrease = combined - fillHeight(geom, liquidVolume, 0) + freeboard * foamShare;
    return Math.max(0, Math.min(heightToRim, levelIncrease));
  });
  let previousFoamHeight = 0;
  let foamStartScale = $state(0.04);
  $effect.pre(() => {
    if (foamH > 0 && foamH !== previousFoamHeight) {
      foamStartScale = Math.min(2, Math.max(0.04, previousFoamHeight / foamH));
    }
    previousFoamHeight = foamH;
  });
  let latestGasAppearance = $state.raw<{ vessel: SceneVessel; release: Effect } | null>(null);
  $effect(() => {
    if (vessel.bubbling && gasRelease) latestGasAppearance = { vessel, release: gasRelease };
  });
  // Keep the relative size readable when motion stops. The marks belong to
  // this scene only and fall away when the next engine frame replaces it.
  const picturedGas = $derived(gasRelease ?? (latestGasAppearance?.vessel === vessel
    ? latestGasAppearance.release : undefined));
  const effervescence = $derived(picturedGas
    ? effervescenceStrength(picturedGas, vessel.liquid?.volume_l ?? 0, vessel.temperature_k, vessel.pressure_pa)
    : vessel.bubbling ? 0.1 : 0);
  /**
   * A stable per-cell fraction in [0,1), from the cell's index alone.
   *
   * GUI-128. The foam head used to be a coloured rectangle with cells on
   * a lattice — `(i * 17) % width` — so every foam in the app had the
   * same bubbles in the same places, in rows. This scatters them, and it
   * does it from the index rather than from `Math.random()` for two
   * reasons: a random scatter re-rolls on every reactive redraw and the
   * foam twitches, and the server-rendered tests could not assert
   * anything about a picture that is different every time.
   *
   * The multipliers are irrational and one PER AXIS, which is the part
   * that took a photograph to get right. The first draft salted a single
   * golden-ratio sequence with an additive offset per axis — and an
   * additive offset of one sequence is the SAME sequence, so x and y were
   * perfectly correlated and every bubble landed on one diagonal band
   * through the middle of the head. A scatter that is a line is a lattice
   * wearing a different hat.
   *
   * So each axis gets its own irrational. The first two are the R2
   * sequence (the plastic number and its square), which is the standard
   * low-discrepancy pair for filling a rectangle: successive indices land
   * far apart in BOTH axes rather than drifting into a stripe.
   */
  const SCATTER_AXES = [
    0.7548776662466927, 0.5698402909980532, 0.6180339887498949, 0.3247179572447460,
    0.8191725133961644, 0.4301597090019467, 0.2451223338516541, 0.9061372198963032,
  ];
  const scatter = (i: number, axis = 0): number => {
    const x = (i + 1) * SCATTER_AXES[axis % SCATTER_AXES.length]!;
    return x - Math.floor(x);
  };
  const foamOverflow = $derived(vessel.foam?.overflow_liters ?? 0);
  const foamColour = $derived(vessel.foam?.srgb ?? [245, 245, 245] as [number, number, number]);
  function startFoamParticle(node: SVGAnimationElement, delay: number) {
    // SMIL's clock belongs to the whole vessel SVG, which may have been
    // standing on the bench before the spill appeared or was replayed.
    node.beginElementAt(delay);
  }
  const snowFraction = $derived(vessel.swelling
    ? Math.min(1, vessel.swelling.swelling_ratio_g_per_g / Math.max(1, vessel.swelling.capacity_g_per_g))
    : 0);
  const snowH = $derived(vessel.swelling ? Math.max(7, FULL_H * (0.22 + snowFraction * 0.68)) : 0);
  const glowStrength = $derived(Math.min(1, (vessel.chemiluminescence?.relative_intensity ?? 0) / 4));
  /* GUI-119. The species the engine could not give a colour to.
     `Appearance.spectral_gaps` has reported these since the optics went in
     and the prose has always said them; until the scene carried them the
     PICTURE painted a confident colour over the admission. Absent on an
     older engine, which is the same as "nothing known to be missing". */
  const spectralGaps = $derived(vessel.liquid?.spectral_gaps ?? []);
  const opticalPhGaps = $derived(vessel.liquid?.optical_ph_gaps ?? []);
  function tOpticalSpeciesName(id: string): string {
    const names = vessel.liquid?.optical_species_names;
    const source = names && Object.prototype.hasOwnProperty.call(names, id) ? names[id] : id;
    return t(typeof source === "string" && source.length > 0 ? source : id);
  }
  const opticalCoverageLabel = $derived([
    spectralGaps.length > 0 ? t("the computed colour is incomplete: no absorption spectrum for {species}", {
      species: spectralGaps.map(tOpticalSpeciesName).join(", "),
    }) : "",
    opticalPhGaps.length > 0 ? t("the computed colour is incomplete: pH is missing or invalid for {species}", {
      species: opticalPhGaps.map(tOpticalSpeciesName).join(", "),
    }) : "",
  ].filter(Boolean).join(" "));

  const persistentEnzymeReadouts = $derived(enzymeReadouts(vessel));
  // The layer stack in pixels, bottom-up: each layer's share of the
  // total height is its share of the total volume, so the drawn split
  // IS the computed split. Falls back to one layer for older scenes.
  const stackedLayers = $derived.by(() => {
    if (!vessel.liquid || liquidH <= 0) return [];
    const source =
      vessel.layers && vessel.layers.length > 0
        ? vessel.layers
        : [
            {
              species: "solution",
              name: t("solution"),
              volume_l: vessel.liquid.volume_l,
              srgb: vessel.liquid.srgb,
              colour_word: vessel.liquid.colour_word,
            },
          ];
    const total = source.reduce((s, l) => s + l.volume_l, 0) || 1;
    let bottom = BOTTOM_Y;
    return source.map((l) => {
      const h = (l.volume_l / total) * liquidH;
      bottom -= h;
      return { ...l, y: bottom, h };
    });
  });
  const emulsionProfile = $derived.by(() => {
    const effect = emulsifyEffect;
    const playback = effect?.emulsion?.playback;
    const host = stackedLayers[0];
    if (!effect || !playback || !host || host.species !== playback.hostSpecies
      || Math.abs(host.volume_l - playback.hostAfterL) > 1e-8) return null;
    const oil = stackedLayers.find((layer) => layer.species === playback.oil.species);
    if (Math.abs((oil?.volume_l ?? 0) - playback.oilAfterL) > 1e-8) return null;
    return { effect, playback };
  });
  let emulsionFrame = $state.raw<{ at: number; progress: number } | null>(null);
  $effect.pre(() => {
    const profile = emulsionProfile;
    if (!profile) return;
    const motion = window.matchMedia("(prefers-reduced-motion: reduce)");
    if (motion.matches) return;
    const duration = profile.effect.durationMs ?? 2200;
    const started = performance.now();
    const halfLife = profile.effect.emulsion?.halfLifeSeconds ?? 0;
    const advance = (time: number) => {
      const progress = Math.min(1, (time - started) / duration);
      emulsionFrame = progress >= 1 ? null : {
        at: profile.effect.at, progress: emulsionProgress(Math.max(0, progress), profile.playback, halfLife),
      };
      if (progress < 1) frame = requestAnimationFrame(advance);
    };
    emulsionFrame = { at: profile.effect.at, progress: 0 };
    let frame = requestAnimationFrame(advance);
    const stop = () => {
      cancelAnimationFrame(frame);
      emulsionFrame = null;
    };
    const reduce = () => { if (motion.matches) stop(); };
    motion.addEventListener("change", reduce);
    return () => {
      stop();
      motion.removeEventListener("change", reduce);
    };
  });
  const emulsionAnimation = $derived(
    emulsionProfile && emulsionFrame?.at === emulsionProfile.effect.at
      ? { ...emulsionProfile.playback, progress: emulsionFrame.progress } : null,
  );
  const paintedLayers = $derived.by(() => {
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
  });
  const paintedCloudiness = $derived.by(() => {
    const final = vessel.liquid?.cloudiness ?? 0;
    return emulsionAnimation
      ? emulsionAnimation.beforeCloudiness + (final - emulsionAnimation.beforeCloudiness) * emulsionAnimation.progress
      : final;
  });
  // Only the top few deposits are drawn; the layer arithmetic counts the
  // same ones, or the stack stops short of the floor.
  const microscopeSolids = $derived(vessel.solids.filter((solid) => !solid.represented_by_bulk_object));
  let microscopeMenuOpen = $state(false);
  // Solids draw as a settled layer. The scene owns pure-solid volume from
  // molar mass and density; the renderer applies one documented perceptual
  // magnifier so bench-scale traces remain visible.
  const bed = $derived(solidBed(geom, vessel.solids));
  const solidH = $derived(bed.height);
  const shownSolids = $derived(bed.visible);
  const shownSolidLayers = $derived(bed.layers);
  const phaseBeds = $derived(
    effects.filter((effect) => {
      // i18n-ok: species IDs identify matching inventory rows.
      const phase = effect.phase;
      if (!phase?.bed || !effectAlive(effect, effectWindowMs(effect.kind), effectClock)) return false;
      const layer = shownSolidLayers[shownSolids.findIndex((solid) => solid.species === phase.species)];
      const final = phase.bed.after;
      return final.h === 0 ? !layer?.h : layer?.h === final.h && layer.y === final.y;
    }),
  );
  const suspensionTop = $derived(BOTTOM_Y - liquidH);
  const suspensionFloor = $derived(Math.max(suspensionTop, BOTTOM_Y - solidH));
  const suspensionDepth = $derived(suspensionFloor - suspensionTop);
  const settlingPopulations = $derived(
    (settlingEffect?.settling?.populations ?? []).slice()
      .sort((a, b) => b.separatedFraction - a.separatedFraction).slice(0, 6),
  );
  const persistentCorrosionReadouts = $derived(corrosionReadouts(vessel.corrosion));
  const persistentAdsorptionReadouts = $derived(adsorptionReadouts(vessel.adsorption));
  const persistentPartitionReadouts = $derived(partitionReadouts(vessel.partition));
  const rgb = (c: [number, number, number]) => `rgb(${c[0]},${c[1]},${c[2]})`;
  // The engine's srgb is TRANSMITTED light: pure water transmits white,
  // and painting that as an opaque white block is the wrong physics on
  // screen. Opacity follows how much the liquid tints — colourless water
  // reads as glassy, saturated permanganate as nearly solid colour.
  const liquidOpacity = (c: [number, number, number]) => {
    const tint = 1 - Math.min(c[0], c[1], c[2]) / 255;
    return 0.16 + 0.78 * tint;
  };
  const tempC = $derived(vessel.temperature_k - 273.15);
  const phReading = $derived(
    vessel.badges.reduce<number | undefined>(
      (value, badge) => (badge.key === "ph" ? badge.value : value),
      undefined,
    ),
  );
  const formatReading = (value: number, digits: number) =>
    value.toLocaleString(i18n.locale === "de" ? "de-DE" : "en-GB", {
      minimumFractionDigits: digits,
      maximumFractionDigits: digits,
    });
  const wavelengthFromUnit = (unit?: string) => {
    const value = unit?.match(/([\d.]+)\s*nm/i)?.[1];
    return value ? Number(value) : null;
  };
  const wavelengthColour = (wavelength: number | null) => {
    if (wavelength === null) return "var(--instrument)";
    const clamped = Math.min(740, Math.max(380, wavelength));
    return `hsl(${270 - ((clamped - 380) / 360) * 270} 88% 54%)`;
  };
  const sealed = $derived(vessel.boundary !== "open");
  // Engine wire tags, not words: the badge showed "pressure_controlled" raw. Values reuse the keys the lids above already translate.
  // Combustion is event-authoritative; temperature still owns glow/steam.
  const burning = $derived(ignitionEffect !== undefined);
  let ignitionFallbackVisible = $state(true);
  // GUI-099: the boil is held at the temperature the ENGINE computed, not at
  // a constant. `state_changed` names the plateau it actually used in
  // `phase.atK` — pressure shift and colligative elevation already in it —
  // and `boiling_point_routed` repeats it whenever the route was not the
  // normal boiling point. Between events scene v1 carries no standing
  // boiling point, so the stage falls back to pure water at one atmosphere
  // rather than inventing a correlation of its own.
  const boilEffect = $derived(latestEffect("boil", effectWindowMs("boil")));
  // GUI-099 scene numbers: the scene now carries `boiling_point_k` as a
  // STANDING value — the vessel's own pressure and its own dissolved
  // particles already in it — so a flask sitting at 350 K under a partial
  // vacuum reads as boiling without waiting for a transition event. The live
  // event still wins while it is on the bench (it is the same number, from
  // the same call), and pure water at one atmosphere remains the fallback
  // for an older engine that carries neither.
  const boilingK = $derived(
    boilEffect?.phase?.atK ?? boilEffect?.temperatureK ?? vessel.boiling_point_k ?? NORMAL_BOILING_K,
  );
  // The actual phase transfer owns the plume. A routed boiling point or
  // unrelated gas event gives a reading of its own, without moving vapour.
  const vapourEffect = $derived(
    effects.filter((effect) => ["boil", "evaporate", "sublimate", "dehydrate"].includes(effect.kind)
      && effect.unit === "mol" && Number.isFinite(effect.reading) && (effect.reading ?? 0) > 0
      && effectAlive(effect, effectWindowMs(effect.kind), effectClock)).at(-1),
  );
  const vapourMoles = $derived(vapourEffect?.reading ?? 0);
  const vapourMag = $derived(vapourIntensity(vapourMoles));
  const boiling = $derived(vessel.liquid !== null && vapourEffect?.kind === "boil");
  const steaming = $derived(!sealed && vapourEffect !== undefined);
  const condensed = $derived(
    effects.filter((effect) => effect.kind === "condense" && Number.isFinite(effect.reading)
      && (effect.reading ?? 0) > 0 && effectAlive(effect, effectWindowMs("condense"), effectClock)).at(-1),
  );
  // Above ~800 K a body glows in the visible, and its colour is a function of
  // temperature alone: the blackbody locus, deep red through amber to white.
  const incandescent = $derived(incandescence(vessel.temperature_k));
  // Condensation beads only once the wall is under the room's dew point —
  // which is why a beaker of ice water runs and a beaker of tap water does not.
  const condensation = $derived(condensationFilm(vessel.temperature_k));
  const dewBefore = $derived(temperatureMotion ? condensationFilm(temperatureMotion.from) : condensation);
  const dewGain = $derived(Math.max(0, condensation - dewBefore));
  // GUI-099 ANIM-2: how many grains, and how big. The count is the amount,
  // the size is the room a mole of THIS substance takes up — so a fluffy
  // hydroxide and a dense sulfate stop drawing the same 1.2 px circle.
  const precipitateEffect = $derived(latestEffect("precipitate", effectWindowMs("precipitate")));
  const dissolveEffect = $derived(latestEffect("dissolve", effectWindowMs("dissolve")));
  const precipitateGrains = $derived(
    depositParticles(
      precipitateEffect?.solid?.moles ?? precipitateEffect?.reading ?? 0,
      precipitateEffect?.solid?.molarVolumeLPerMol ?? FALLBACK_MOLAR_VOLUME_L,
    ),
  );
  const dissolveGrains = $derived(
    depositParticles(
      dissolveEffect?.solid?.moles ?? dissolveEffect?.reading ?? 0,
      dissolveEffect?.solid?.molarVolumeLPerMol ?? FALLBACK_MOLAR_VOLUME_L,
    ),
  );
  // GUI-099 ANIM-2: the gas above the liquid, and where the lid that holds
  // it belongs. Exact where the engine named the trapped moles — V = nRT/P,
  // at the scene's own pressure and temperature — and Boyle's law off the
  // free volume and the scene's pressure once that event's window closes.
  // The piston used to be drawn at y=16 whatever the pressure, so squeezing
  // a gas moved nothing on screen.
  const sealEffect = $derived(latestEffect("seal", effectWindowMs("seal")));
  const capacityL = $derived(geom.capacity_ml / 1000);
  const freeVolumeL = $derived(Math.max(0, capacityL - (vessel.liquid?.volume_l ?? 0)));
  const headspace = $derived.by(() => {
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
      if (volumeL > 0) return { volumeL, moles: control.trappedGasMoles, pressurePa, source: "ideal-gas" };
    }
    const sealed = sealEffect?.headspace;
    if (sealed && sealed.volumeL > 0) {
      return { volumeL: sealed.volumeL, moles: sealed.moles, pressurePa, source: "engine" };
    }
    if (vessel.boundary !== "open" && pressurePa > 0) {
      return { volumeL: compressedVolumeL(freeVolumeL, pressurePa), moles: 0, pressurePa, source: "boyle" };
    }
    return { volumeL: freeVolumeL, moles: 0, pressurePa, source: "geometry" };
  });
  const liquidTopY = $derived(BOTTOM_Y - liquidH);
  const pistonY = $derived(
    Math.max(
      6,
      Math.min(
        liquidTopY - 2,
        BOTTOM_Y - fillHeight(geom, Math.min(capacityL, (vessel.liquid?.volume_l ?? 0) + headspace.volumeL), 0),
      ),
    ),
  );
  // A gas held above atmospheric reads denser. One atmosphere is invisible.
  const headspaceTint = $derived(
    Math.min(0.5, Math.max(0, (headspace.pressurePa - 101_325) / 400_000)),
  );
  // GUI-099 ANIM-3: three things the engine has always computed and the
  // bench has never drawn.
  const fermentEffect = $derived(latestEffect("ferment", effectWindowMs("ferment")));
  const uvEffect = $derived(latestEffect("uv", effectWindowMs("uv")));
  // GUI-099 ANIM-5: four more events that moved a real quantity and drew
  // nothing at all, plus the corrosion extent PR 4 put on the wire and
  // left unread.
  const absorbEffect = $derived(latestEffect("absorb", effectWindowMs("absorb")));
  const partitionEffect = $derived(latestEffect("headspace-partition", effectWindowMs("headspace-partition")));
  const headspaceSettledEffect = $derived(latestEffect("headspace-equilibrium", effectWindowMs("headspace-equilibrium")));
  const supersaturateEffect = $derived(latestEffect("supersaturate", effectWindowMs("supersaturate")));
  const corrodeEffect = $derived(latestEffect("corrode", effectWindowMs("corrode")));
  // GUI-099 ANIM-6: six more. `reacted` is the commonest event on the
  // bench and drew nothing in the vessel at all; `neutralised` is the
  // commonest reaction a school lab runs and had nothing against it.
  const reactEffect = $derived(latestEffect("react", effectWindowMs("react")));
  const exothermEffect = $derived(latestEffect("exotherm", effectWindowMs("exotherm")));
  const neutraliseEffect = $derived(latestEffect("neutralise", effectWindowMs("neutralise")));
  const bubbleRideEffect = $derived(latestEffect("bubble-ride", effectWindowMs("bubble-ride")));
  const adsorbEffect = $derived(latestEffect("adsorb", effectWindowMs("adsorb")));
  const thickenEffect = $derived(latestEffect("thicken", effectWindowMs("thicken")));
  // GUI-099 ANIM-7: the last six rows the audit still listed as missing.
  const flameStarvedEffect = $derived(latestEffect("flame-starve", effectWindowMs("flame-starve")));
  const autoignitionEffect = $derived(latestEffect("below-autoignition", effectWindowMs("below-autoignition")));
  // The audit's one row that could not be closed from the client: the
  // engine now names WHICH absence, so there is something to draw.
  const didNotIgniteEffect = $derived(latestEffect("did-not-ignite", effectWindowMs("did-not-ignite")));
  const spikeEffect = $derived(latestEffect("spike", effectWindowMs("spike")));
  const solutePartitionEffect = $derived(latestEffect("solute-partition", effectWindowMs("solute-partition")));
  const osmosisEffect = $derived(latestEffect("osmosis", effectWindowMs("osmosis")));
  const thermalEquilibriumEffect = $derived(latestEffect("thermal-equilibrium", effectWindowMs("thermal-equilibrium")));
  // GUI-099 ANIM-8: the rows that had a visual driven by a CONSTANT.
  const plateEffect = $derived(latestEffect("plate", effectWindowMs("plate")));
  const consumeEffect = $derived(latestEffect("consume", effectWindowMs("consume")));
  const grindEffect = $derived(latestEffect("grind", effectWindowMs("grind")));
  const decayEffect = $derived(latestEffect("decay", effectWindowMs("decay")));
  // GUI-099 ANIM-9: the last three rows that drew from a constant.
  const gelSetEffect = $derived(latestEffect("gel-set", effectWindowMs("gel-set")));
  const mixEffect = $derived(latestEffect("swirl", effectWindowMs("swirl")));
  const dehydrateEffect = $derived(latestEffect("dehydrate", effectWindowMs("dehydrate")));
  const rehydrateEffect = $derived(latestEffect("rehydrate", effectWindowMs("rehydrate")));
  // The scene's standing conversion, which had a caption and no picture:
  // milk clouded with undigested substrate clears as the enzyme works.
  const substrateTurbidity = $derived(
    persistentEnzymeReadouts.length > 0
      ? Math.min(...persistentEnzymeReadouts.map((row) => substrateClearing(row.percent / 100)))
      : 1,
  );
  // GUI-099 scene numbers: frost forms below the temperature THIS liquid
  // freezes at, which the engine computes with the colligative depression
  // its solutes bought. 272 K was a constant that made brine frost early and
  // every non-aqueous liquid frost at water's threshold.
  //
  // …and `?? 272` put that constant back for the one case it was named
  // after (2026-09-11). Since the engine derives the liquidus from the
  // solvent's activity it also WITHHOLDS it where it will not claim one —
  // a saturated brine's liquidus is past the eutectic boundary the solver
  // refuses to cross, so `melting_point_k` arrives absent and this fell
  // back on frosting it at 272 K, which is 20 K early. An absent melting
  // point is the engine saying it does not know, and the honest picture of
  // not knowing is no frost rather than water's. The temperature sweep can
  // show a decrease anywhere on the thermometer's range.
  const frosty = $derived(
    vessel.melting_point_k !== undefined && vessel.temperature_k < vessel.melting_point_k,
  );
  const cold = $derived(Math.min(1, Math.max(0, (273.15 - vessel.temperature_k) / 60)));
  const motionMag = $derived(Math.max(mag("swirl", effectWindowMs("swirl")), mag("burst", effectWindowMs("burst")), mag("heat", effectWindowMs("heat")), mag("cool", effectWindowMs("cool"))));
  // A melt is the engine saying the ice went: the frost recedes with it.
  const frostIntensity = $derived(
    Math.max(cold, mag("freeze", effectWindowMs("freeze"))) * (1 - mag("melt", effectWindowMs("melt"))),
  );
  const apparatusOperating = $derived(
    apparatusWorking ||
      (deployedTool === "stir" && active("swirl", effectWindowMs("swirl"))) ||
      (deployedTool === "heat" && active("heat", effectWindowMs("heat"))) ||
      (deployedTool === "cool" && active("cool", effectWindowMs("cool"))) ||
      (deployedTool === "sweep" && active("sweep", effectWindowMs("sweep"))) ||
      (deployedTool === "irradiate" && active("irradiate", effectWindowMs("irradiate"))) ||
      (deployedTool === "electrolyse" && active("electrolyse", effectWindowMs("electrolyse"))),
  );
  const activeTool = $derived(deployedTool ?? linkedTool);
  const apparatusTitle = $derived(
    activeTool
      ? activeTool === "burette"
        ? "burette"
        : APPARATUS.find((spec) => spec.verb === activeTool)?.title ?? activeTool
      : null,
  );
  const apparatusRelationship = $derived(
    apparatusTitle
      ? linkedTool
        ? t("{tool} workstation for vessel v{vessel}", { tool: t(apparatusTitle), vessel: vessel.id + 1 })
        : t("{tool} installed: {state}", { tool: t(apparatusTitle), state: t(apparatusOperating ? "running…" : "ready") })
      : null,
  );

  // The animated layer (GUI-134). Everything it is told comes from the
  // values above, which are the engine's; `fxPlan.ts` turns them into areas
  // and rates and is where that mapping is tested. While the layer is live
  // the SVG marks it stands in for are made transparent, never removed: they
  // still carry the labels, the tooltips and every data-* number.
  let fxLive = $state(false);
  let foamBornS = $state<number | null>(null);
  let foamHalfLifeS = $state<number | undefined>(undefined);
  $effect(() => {
    if (!vessel.foam) {
      foamBornS = null;
      foamHalfLifeS = undefined;
      return;
    }
    if (foamBornS === null || foamBornS > vessel.elapsed_s) foamBornS = vessel.elapsed_s;
    const named = foamEffect?.foam?.halfLifeSeconds;
    if (named !== undefined) foamHalfLifeS = named;
  });
  /** Highlights run down the drawn wall, so a flask's follow its shoulders. */
  const sheenPaths = $derived.by(() => {
    const glass = profileFor(geom);
    const run = (from: number, to: number, x: (y: number) => number): string =>
      Array.from({ length: 15 }, (_, i) => from + ((to - from) * i) / 14)
        .map((y, i) => `${i === 0 ? "M" : "L"} ${x(y).toFixed(2)} ${y.toFixed(2)}`)
        .join(" ");
    const top = glass.rimY;
    return {
      left: run(top + 5, BOTTOM_Y - 8, (y) => glass.left(y) + 3.5),
      right: run(top + 10, BOTTOM_Y - 14, (y) => glass.right(y) - 4),
    };
  });
  /** The mouth of the glass, as the ring it is. */
  const rim = $derived.by(() => {
    const glass = profileFor(geom);
    const rx = (glass.rimRight - glass.rimLeft) / 2 + 1;
    return { cx: (glass.rimLeft + glass.rimRight) / 2, y: glass.rimY, rx, ry: Math.min(2.4, rx * 0.12 + 0.6) };
  });
  /** A layer's surface between the walls at its own height. */
  const surfaceLip = (y: number, h: number): { lens: string; near: string } => {
    const glass = profileFor(geom);
    const [l, r] = [glass.left(y + 0.5), glass.right(y + 0.5)];
    const dip = Math.min(2.6, h * 0.45, (r - l) * 0.09);
    const near = `M ${l} ${y} Q ${(l + r) / 2} ${y + dip * 2} ${r} ${y}`;
    return { near, lens: `${near} Q ${(l + r) / 2} ${y - dip * 1.2} ${l} ${y} Z` };
  };
  /** A product is on no shelf, but the engine's scene has its colour. */
  const grainColour = (effect: Effect): string | undefined => {
    const made = vessel.solids.find((solid) => solid.species === effect.species)?.srgb;
    return effect.solid?.colour ?? (made ? `rgb(${made.join(",")})` : undefined);
  };
  /** The suspended solid's own colour: lead iodide is a yellow cloud. */
  const cloudFill = $derived(`rgb(${cloudColour(vessel).join(",")})`);
  const unit = (c: readonly [number, number, number]): Rgb => [c[0] / 255, c[1] / 255, c[2] / 255];
  /** The old gesture, for a pour that is not acted out: never after one that was. */
  const carriedOut = new Set<number>();
  const rocking = $derived.by(() => {
    for (const run of pourOut) carriedOut.add(run.at);
    return effects.some((effect) => effect.kind === "pour" && !carriedOut.has(effect.at)
      && effectAlive(effect, effectWindowMs("pour"), effectClock));
  });
  // Foam, gas and grains belong to the mixture, so they wait for the stream.
  let planBefore: FxPlan | null = null;
  const fxPlan = $derived.by((): FxPlan => {
    if (awaitingPour && planBefore) return planBefore;
    return (planBefore = currentPlan());
  });
  const currentPlan = (): FxPlan => {
    const glass = profileFor(geom);
    const surfaceY = BOTTOM_Y - liquidH;
    const wet = liquidH > 0;
    const topLayer = stackedLayers[stackedLayers.length - 1];
    const head = vessel.foam
      ? foamTarget({
          volumeLiters: vessel.foam.volume_liters,
          overflowLiters: vessel.foam.overflow_liters,
          srgb: foamColour,
          liquidLiters: vessel.liquid?.volume_l ?? 0,
          halfLifeSeconds: foamHalfLifeS,
          ageSeconds: Math.max(0, vessel.elapsed_s - (foamBornS ?? vessel.elapsed_s)),
          gasMs: ventEffect?.durationMs,
        }, geom, glass, surfaceY)
      : null;
    const gas: FxPlan["gas"] = [];
    // The electrodes draw their own bubbles, each at its pole.
    if (wet && !electrolysisEffect && (vessel.bubbling || active("vent", effectWindowMs("vent")))) {
      const strength = mag("vent", effectWindowMs("vent"));
      const rate = ventEffect?.gasProduction?.molesPerSecond;
      gas.push(gasSource("fizz", strength, rate === undefined ? 2.4 - strength * 1.2 : bubblePeriodS(rate)));
    }
    if (wet && boiling) gas.push(gasSource("boil", vapourMag, Math.max(0.5, 1.5 - vapourMag * 0.95)));
    if (wet && fermentEffect?.fermentation) {
      gas.push(gasSource("ferment", fermentEffect.magnitude, bubblePeriodS(fermentEffect.fermentation.molesPerSecond)));
    }
    const grains: FxPlan["grains"] = [];
    if (wet && precipitateEffect && precipitateGrains.count > 0) {
      grains.push(grainFall(precipitateEffect.at, precipitateGrains, parseColour(grainColour(precipitateEffect), [0.93, 0.95, 0.97]), false));
    }
    if (wet && dissolveEffect && dissolveGrains.count > 0) {
      grains.push(grainFall(dissolveEffect.at + 0.5, dissolveGrains, parseColour(grainColour(dissolveEffect), [0.93, 0.95, 0.97]), true));
    }
    const burst = latestEffect("burst", effectWindowMs("burst"));
    return {
      surfaceY,
      floorY: BOTTOM_Y,
      depositY: BOTTOM_Y - solidH,
      liquidColour: unit(topLayer?.srgb ?? [226, 238, 245]),
      foam: head ? { ...head, tint: unit(foamColour) } : null,
      gas,
      // A lid keeps its vapour; the sealed vessel's own marks say so.
      vapour: steaming && vessel.boundary === "open"
        ? vapourPlan(vapourMag, !boiling && vessel.temperature_k < 283)
        : null,
      grains,
      flame: burning && ignitionFallbackVisible
        ? flamePlan(mag("ignite", effectWindowMs("ignite")), parseColour(latestFlameColour, [1, 0.549, 0]), scatter(vessel.id), glass, solidH > 0 && !wet ? BOTTOM_Y - solidH : surfaceY)
        : null,
      burst: burst ? { at: burst.at, magnitude: burst.magnitude } : null,
    };
  };

  const reducedMotion =
    typeof matchMedia !== "undefined" &&
    matchMedia("(prefers-reduced-motion: reduce)").matches;
  const buretteFraction = $derived(
    titrationPlayback ? Math.min(1, titrationPlayback.delivered / (titrationPlayback.total || 1)) : 0,
  );
  const glassWidth = $derived(roomy
    ? `clamp(96px,min(26vw,28vh),${Math.round(geom.svgW * 2.6)}px)`
    : `min(clamp(64px,14vw,${geom.svgW}px),var(--comparison-glass-max,104px))`);
</script>

<figure
  class="vessel"
  class:selected
  class:roomy
  class:drop-ready={dropReady}
  class:transfer-target={transferTarget}
  class:workstation-target={linkedTool !== null}
  class:whirling={active("swirl", effectWindowMs("swirl"))}
  class:apparatus-working={apparatusOperating}
  class:bursting={active("burst", effectWindowMs("burst"))}
  class:fx-foam={fxLive && fxPlan.foam !== null}
  class:fx-gas={fxLive && fxPlan.gas.length > 0}
  class:fx-vapour={fxLive && fxPlan.vapour !== null}
  class:fx-grains={fxLive && fxPlan.grains.length > 0}
  class:fx-flame={fxLive && fxPlan.flame !== null}
  class:fx-burst={fxLive && fxPlan.burst !== null}
  class:fx-liquid={liquidPhase.live}
  class:awaiting-pour={awaitingPour}
  class:awaiting-solid={awaitingPour && arriving.some((effect) => effect.kind === "precipitate")}
  class:aloft={liquidPhase.aloft}
  data-vessel-id={vessel.id}
  data-temperature-k={vessel.temperature_k.toFixed(2)}
  data-boiling-k={boilingK.toFixed(2)}
  style={`--glass-width:${glassWidth};--swirl-duration:${2.2 - motionMag * 1.25}s;--stir-duration:${1.15 - motionMag * 0.65}s`}
>
  {#if onmicroscope && microscopeSolids.length > 0}
    {#if microscopeSolids.length === 1}
      {@const solid = microscopeSolids[0]!}
      <button type="button" class="microscope-control microscope-icon"
        aria-label={t("Examine {solid}", { solid: t(solid.name) })}
        title={t("Examine {solid}", { solid: t(solid.name) })}
        onclick={() => onmicroscope?.(vessel.id, solid.species)}><ToolIcon name="magnifier" /></button>
    {:else}
      <!-- Escape works from both the trigger and the substance options. -->
      <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
      <details class="microscope-control" bind:open={microscopeMenuOpen}
        onfocusout={(event) => {
          if (event.relatedTarget instanceof Node && !event.currentTarget.contains(event.relatedTarget)) microscopeMenuOpen = false;
        }}
        onkeydown={(event) => {
          if (event.key !== "Escape" || !microscopeMenuOpen) return;
          event.stopPropagation();
          microscopeMenuOpen = false;
          event.currentTarget.querySelector("summary")?.focus();
        }}>
        <summary class="microscope-icon" aria-label={t("Reaction microscope")} title={t("Reaction microscope")}>
          <ToolIcon name="magnifier" />
        </summary>
        <div class="microscope-options">
          {#each microscopeSolids as solid (solid.species)}
            <button type="button" onclick={() => {
              microscopeMenuOpen = false;
              onmicroscope?.(vessel.id, solid.species);
            }}>{t(solid.name)}</button>
          {/each}
        </div>
      </details>
    {/if}
  {/if}
  <button
    class="glassbtn"
    class:pouring={rocking}
    aria-label={`${t(vessel.label)} v${vessel.id + 1}: ${t(vessel.words)}${transferTarget ? ` · ${t("transfer target")}` : ""}${apparatusRelationship ? ` · ${apparatusRelationship}` : ""}`}
    aria-pressed={selected}
    onclick={(event) => {
      const solid = (event.target as Element).closest(".scene-solid[data-species]")?.getAttribute("data-species");
      if (solid && onmicroscope) onmicroscope(vessel.id, solid);
      else onselect?.(vessel.id);
    }}
    ondragover={(e) => {
      if (e.dataTransfer?.types.includes("application/x-kero-species")) {
        e.preventDefault();
        dropReady = true;
      }
    }}
    ondragleave={() => (dropReady = false)}
    {ondrop}
  >
  <!--
    GUI-094 — the vessel deserves the room.

    The old rule was `clamp(64px, 14vw, svgW)`, and `svgW` is 150 for a
    beaker. At a 1600 px window `14vw` is 224 px and the clamp threw it
    away: one beaker alone on a 1024 x 779 bench was held to 150 x 210 by
    a constant, which is 3.9% of the pane it had to itself. Measured on
    the deployed bench, not estimated — and it is why effects that ARE
    drawn to scale do not read as anything: a spill scaled perfectly
    inside a small picture is still a small picture.

    With the bench to itself the cap lifts to 2.6x the glassware's own
    figure and the preferred size becomes a share of the bench's smaller
    axis rather than of the viewport's width, so a short wide window does
    not produce a vessel taller than the counter it stands on. `svgW`
    still sets the RATIO between the glassware: a test tube does not
    become a beaker, it becomes a larger test tube.

    Unchanged the moment a second vessel arrives, because then the room is
    not this one's to take.
  -->
  <svg
    viewBox="0 0 100 140"
    class:releasing-vapour={steaming}
    class:overflowing-foam={foamOverflow > 0 && !sealed}
    role="img"
    style="width:var(--glass-width)"
  >
    <title>{t(vessel.words)}</title>
    <circle data-pour-mouth cx="50" cy={geom.rimY} r="0.5" opacity="0" aria-hidden="true" />
    <circle data-pour-lip="-1" cx={geom.rimInset} cy={geom.rimY} r="0.5" opacity="0" aria-hidden="true" />
    <circle data-pour-lip="1" cx={100 - geom.rimInset} cy={geom.rimY} r="0.5" opacity="0" aria-hidden="true" />
    {#if liquidH > 0}
      <circle data-pour-surface cx="50" cy={BOTTOM_Y - liquidH} r="0.5" opacity="0" aria-hidden="true" />
    {/if}
    <defs>
      <clipPath id={`vclip-${vessel.id}`}>
        <path d={geom.inner} />
      </clipPath>
      <clipPath id={`vwet-${vessel.id}`}>
        <rect x="0" y={BOTTOM_Y - liquidH} width="100" height={liquidH + 4} />
      </clipPath>
      <!-- While the liquid layer runs it lies behind this drawing, so what
           stands behind the liquid has to be dimmed by the liquid here. -->
      <mask id={`vbehind-${vessel.id}`} maskUnits="userSpaceOnUse" x="-20" y="-20" width="140" height="180">
        <rect x="-20" y="-20" width="140" height="180" fill="white" />
        <g clip-path={`url(#vwet-${vessel.id})`}>
          <path d={geom.inner} fill="black" fill-opacity={liquidH > 0 && stackedLayers[0] ? 1 - (1 - liquidOpacity(stackedLayers[0].srgb)) * (1 - 0.85 * (vessel.liquid?.cloudiness ?? 0)) : 0} />
        </g>
      </mask>
      <clipPath id={`inspect-clip-${vessel.id}`}>
        <circle cx="77" cy="39" r="18" />
      </clipPath>
      <!-- Horizontal glass-curvature tint: denser at the walls, near-clear
           in the middle — what makes a cylinder read as round.

           GUI-118: five stops were enough at 150 px wide. At 257 px a
           lone vessel is three times the area and the same five stops
           read as flat bands, so the falloff is now sampled closely
           enough to stay a curve, and the light has a direction: a
           specular streak near the left quarter and a darker turned-away
           wall on the right. This is PRESENTATION of the shape the scene
           already fixes — no refractive index is modelled and none is
           claimed. Colours are theme tokens, because a pale blue fixed
           in the markup reads as glass on the light bench and as a smear
           on the dark one. -->
      <linearGradient id={`vglass-${vessel.id}`} x1="0" y1="0" x2="1" y2="0">
        <stop class="glass-wall" offset="0" stop-opacity="0.30" />
        <stop class="glass-wall" offset="0.05" stop-opacity="0.19" />
        <stop class="glass-wall" offset="0.11" stop-opacity="0.09" />
        <stop class="glass-specular" offset="0.17" stop-opacity="0.30" />
        <stop class="glass-specular" offset="0.23" stop-opacity="0.08" />
        <stop class="glass-core" offset="0.34" stop-opacity="0.03" />
        <stop class="glass-core" offset="0.62" stop-opacity="0.04" />
        <stop class="glass-wall" offset="0.79" stop-opacity="0.10" />
        <stop class="glass-wall" offset="0.90" stop-opacity="0.18" />
        <stop class="glass-wall" offset="1" stop-opacity="0.30" />
      </linearGradient>
      <!-- Vertical depth over the liquid: lit at the surface, dim at the
           bottom. Pure shading — the colour underneath stays the engine's.
           The dark half is now three stops so the ramp does not show a
           hard shoulder when the vessel is drawn large. -->
      <linearGradient id={`vdepth-${vessel.id}`} x1="0" y1="0" x2="0" y2="1">
        <stop class="glass-specular" offset="0" stop-opacity="0.18" />
        <stop class="glass-specular" offset="0.08" stop-opacity="0.07" />
        <stop class="glass-depth" offset="0.3" stop-opacity="0" />
        <stop class="glass-depth" offset="0.68" stop-opacity="0.07" />
        <stop class="glass-depth" offset="1" stop-opacity="0.2" />
      </linearGradient>
      {#if vessel.foam}
        <linearGradient id={`vfoam-${vessel.id}`} x1="0" y1="0" x2="0" y2="1"
          style={`--foam-colour:${rgb(foamColour)}`}>
          <stop class="foam-gradient-top" offset="0" />
          <stop class="foam-gradient-cell" offset="0.45" />
          <stop class="foam-gradient-base" offset="1" />
        </linearGradient>
      {/if}
      <!-- GUI-119: the mark for a colour the model could not finish.
           A hatch, because hatching is what a chart draws over the region
           it has no data for: it says "this is not fully known" without
           adding a single fact about the liquid. It deliberately carries
           NO hue — the whole content of the signal is that no hue could be
           computed, and tinting the gap would invert it.

           Two strokes per tile, one light and one dark, half a pitch
           apart. The liquid underneath is an arbitrary engine colour in an
           arbitrary theme, and a single-tone hatch disappears against half
           of them; a pair cannot. Both are existing glass tokens, defined
           on all three benches.

           `userSpaceOnUse` in the same fixed viewBox as everything else,
           so the pitch is the same number of user units at 64 px as at
           257 px and the hatch scales with the drawing instead of
           re-tiling into noise.

           Defined on every vessel rather than only on a marked one. A
           `<defs>` entry paints nothing, and the pitch and the two stroke
           colours are exactly what goes silently wrong — a token renamed,
           a tile shrunk past legibility. Leaving it here lets the browser
           audit measure the real thing at the real drawn scale without
           having to manufacture a gap first. -->
      <pattern
        id={`vgap-${vessel.id}`}
        patternUnits="userSpaceOnUse"
        width="8"
        height="8"
      >
        <path class="gap-hatch-under" d="M -2 2 L 2 -2 M 0 8 L 8 0 M 6 10 L 10 6" />
        <path class="gap-hatch-over" d="M 0 2 L 4 -2 M 2 8 L 10 0 M 8 10 L 12 6" />
      </pattern>
      <radialGradient id={`vglow-${vessel.id}`}>
        <stop offset="0" stop-color="#5de8ff" stop-opacity="0.9" />
        <stop offset="0.45" stop-color="#28aee9" stop-opacity="0.5" />
        <stop offset="1" stop-color="#1770d8" stop-opacity="0" />
      </radialGradient>
    </defs>

    <!-- The contact with the bench top, drawn before anything else so it
         lies under the glass rather than on it. It is where the stack
         MEETS the counter, not a decorative drop shadow: `footingY` moves
         it onto the appliance's base when an appliance is carrying the
         glassware. -->
    <!-- Which vessel the next action goes to. It is drawn on the counter
         and not around the figure: the panel that used to say it hid the
         bench and the neighbouring glass. -->
    <g mask={liquidPhase.live && !liquidPhase.aloft ? `url(#vbehind-${vessel.id})` : undefined}>
    <ellipse
      class="selection-ring"
      cx="50"
      cy={Math.min(FOOTING_Y + 0.6, 133.6)}
      rx={Math.min(48.5, Math.max(16, geom.iw * 0.62) + 4)}
      ry="5.4"
      aria-hidden="true"
    />
    <ellipse
      class="bench-footing"
      cx="50"
      cy={FOOTING_Y}
      rx={Math.max(16, geom.iw * 0.62)}
      ry="3.4"
      aria-hidden="true"
    />
    </g>

    {#if active("swirl", effectWindowMs("swirl")) && liquidH > 0 && stirEffect?.stir && deployedTool !== "stir"}
      <!-- Under the glass, where a stirrer stands; it used to be drawn in it. -->
      <g class="stir-plate" aria-hidden="true">
        <rect x="16" y={BOTTOM_Y + 2} width="68" height="8.5" rx="2.5" />
        <circle cx="76" cy={BOTTOM_Y + 6.2} r="1.7" />
      </g>
    {/if}

    {#if vessel.chemiluminescence && glowStrength > 0.002}
      <g class="computed-glow" aria-hidden="true" style={`--glow-strength:${glowStrength}`}>
        <ellipse cx="50" cy={BOTTOM_Y - Math.max(liquidH, 10) / 2} rx="39" ry={Math.max(29, liquidH * 0.8)} fill={`url(#vglow-${vessel.id})`} />
      </g>
    {/if}

    <g clip-path={`url(#vclip-${vessel.id})`}>
    <!-- The empty glass itself, before any contents. -->
    <path class="glass-tint" d={geom.inner} fill={`url(#vglass-${vessel.id})`} />
    {#if vessel.liquid && liquidH > 0}
      <!-- Layers (GUI-058): the engine's computed phase split, drawn
           bottom-up — hexane floats on water because the LLE said so.
           A mixed solution is one layer and renders exactly as before. -->
      {#each paintedLayers as layer, index (layer.species + ":" + index)}
        {#if layer.h > 0}
        <rect
          class="scene-liquid-layer"
          x={INNER_X}
          y={layer.y}
          width={INNER_W}
          height={layer.h}
          fill={rgb(layer.srgb)}
          opacity={liquidOpacity(layer.srgb)}
          data-species={layer.species}
          data-volume-l={layer.volume_l.toFixed(6)}
          data-srgb={layer.srgb.join(",")}
        >
          <title>{t(layer.colour_word)} {t(layer.name)}</title>
        </rect>
        {@const lip = surfaceLip(layer.y, layer.h)}
        <!-- The surface, seen from a little above: a thin lens between the
             walls this glass has at that height, its near edge dark. -->
        <path class="meniscus" d={lip.lens} />
        <path class="meniscus-shade" d={lip.near} />
        {/if}
      {/each}
      {#each persistentPartitionReadouts as split (split.species)}
        {@const lower = stackedLayers.find((layer) => layer.species === split.lower_solvent)}
        {@const upper = stackedLayers.find((layer) => layer.species === split.upper_solvent)}
        {#if lower && upper}
          <!-- Two magnitude bars at the layers they describe. They show an
               equilibrium share, never travel, mixing speed, or molecules. -->
          <g
            class="partition-marker"
            data-species={split.species}
            data-fraction-lower={split.fractionLower.toFixed(4)}
          >
            <rect x={INNER_X + 5} y={lower.y + lower.h / 2 - 1.5} width={Math.max(1, 22 * split.fractionLower)} height="3" rx="1" />
            <rect x={INNER_X + 5} y={upper.y + upper.h / 2 - 1.5} width={Math.max(1, 22 * split.fractionUpper)} height="3" rx="1" />
            <title>{t("computed equilibrium shares in the lower and upper layers; bars are not a mass-transfer animation")}</title>
          </g>
        {/if}
      {/each}
      {#if paintedCloudiness > 0.01}
        <!-- Suspended solid, scattering across the whole liquid column.
             The number is the engine's `cloudiness`; only the 0.85 is a
             drawing choice, so a fully opaque suspension still reads as
             a vessel rather than a white rectangle. -->
        <rect
          class="turbidity-veil"
          x={INNER_X}
          y={BOTTOM_Y - liquidH}
          width={INNER_W}
          height={liquidH}
          fill={cloudFill}
          opacity={0.85 * paintedCloudiness}
          data-cloudiness={vessel.liquid.cloudiness.toFixed(4)}
        />
      {/if}
      <rect
        class="liquid-depth"
        x={INNER_X}
        y={BOTTOM_Y - liquidH}
        width={INNER_W}
        height={liquidH}
        fill={`url(#vdepth-${vessel.id})`}
      />
      <!-- A clear liquid is seen by its edge, where it bends the bench behind
           it. Two strokes of the silhouette itself, so a cone's edge slopes;
           neutral, so the colour in the middle is still the engine's. -->
      <g class="liquid-edge" clip-path={`url(#vwet-${vessel.id})`} aria-hidden="true">
        <path class="wide" d={geom.inner} />
        <path class="fine" d={geom.inner} />
      </g>
      {#if temperatureMotion}
        {@const warming = temperatureMotion.delta > 0}
        {@const sign = warming ? -1 : 1}
        {@const arc = Math.min(4, liquidH * .15)}
        {@const origin = warming ? BOTTOM_Y - arc : BOTTOM_Y - liquidH + arc}
        {@const travel = sign * (liquidH - 2 * arc)}
        {@const count = Math.round(3 + 3 * temperatureMotion.magnitude)}
        {#key temperatureMotion.at}
          <g class="temperature-motion" class:warming
            data-from-k={temperatureMotion.from} data-to-k={temperatureMotion.to} data-delta-k={temperatureMotion.delta}
            style={`--thermal-travel:${travel}px;--thermal-strength:${.45 + .45 * temperatureMotion.magnitude}`}>
            <title>{t("temperature change")} · {formatReading(temperatureMotion.from - 273.15, 1)} °C → {formatReading(temperatureMotion.to - 273.15, 1)} °C</title>
            {#each Array.from({ length: count }, (_, i) => i) as i (i)}
              {@const halfWidth = INNER_W * (.23 + .20 * scatter(i, 2))}
              <path class="temperature-band"
                d={`M ${50 - halfWidth} ${origin} Q 50 ${origin + arc * sign} ${50 + halfWidth} ${origin}`}
                style={`--thermal-delay:${i * .17}s`} />
            {/each}
            <path class="temperature-direction"
              d={`M 50 ${BOTTOM_Y - liquidH / 2 - arc * sign} v ${arc * sign * 2} m -3 ${-arc * sign} l 3 ${arc * sign} l 3 ${-arc * sign}`} />
          </g>
        {/key}
      {/if}
      {#if spectralGaps.length > 0 || opticalPhGaps.length > 0}
        <!-- The colour above is incomplete and the engine named the part
             it could not compute. The hatch covers the liquid column the
             claim was made about, and nothing else: the glass, the foam
             and the deposit are not what is in doubt. -->
        <g class="spectral-gap" data-gaps={spectralGaps.join(",")} data-ph-gaps={opticalPhGaps.join(",")}>
          <rect
            class="spectral-gap-hatch"
            x={INNER_X}
            y={BOTTOM_Y - liquidH}
            width={INNER_W}
            height={liquidH}
            fill={`url(#vgap-${vessel.id})`}
          />
          <title>{opticalCoverageLabel}</title>
        </g>
      {/if}
    {/if}

    {#if vessel.swelling && snowH > 0}
      <g class="swollen-snow">
        <title>{t("computed superabsorbent snow: {water} g water retained, {ratio} times the dry polymer mass", {
          water: vessel.swelling.retained_water_g.toFixed(1),
          ratio: vessel.swelling.swelling_ratio_g_per_g.toFixed(1),
        })}</title>
        <path d={`M ${INNER_X - 2} ${BOTTOM_Y} L ${INNER_X - 2} ${BOTTOM_Y - snowH * 0.48} Q ${INNER_X + INNER_W * 0.16} ${BOTTOM_Y - snowH * 0.68} ${INNER_X + INNER_W * 0.30} ${BOTTOM_Y - snowH * 0.62} Q 50 ${BOTTOM_Y - snowH * 1.02} ${INNER_X + INNER_W * 0.68} ${BOTTOM_Y - snowH * 0.67} Q ${INNER_X + INNER_W * 0.88} ${BOTTOM_Y - snowH * 0.76} ${INNER_X + INNER_W + 2} ${BOTTOM_Y - snowH * 0.46} L ${INNER_X + INNER_W + 2} ${BOTTOM_Y} Z`} />
        {#each Array.from({ length: 13 }, (_, i) => i) as i (i)}
          <circle cx={INNER_X + 3 + ((i * 17) % Math.max(7, INNER_W - 6))} cy={BOTTOM_Y - 3 - ((i * 13) % Math.max(5, snowH * 0.55))} r={0.65 + (i % 3) * 0.25} />
        {/each}
      </g>
    {/if}

    {#if vessel.emulsion && vessel.emulsion.dispersed_fraction > 0.001 && vessel.liquid && liquidH > 0}
      {@const dispersed = Math.min(1, vessel.emulsion.dispersed_fraction)}
      {@const retained = emulsionAnimation ? Math.min(emulsionAnimation.beforeL, emulsionAnimation.afterL) : vessel.emulsion.dispersed_volume_l}
      {@const dropCount = retained > 0 ? Math.ceil(26 * dispersed * retained / vessel.emulsion.dispersed_volume_l) : 0}
      {@const dropR = Math.max(.6, Math.min(3, Math.cbrt(retained / Math.max(1, dropCount) / 2e-6)))}
      {@const carrierTop = paintedLayers[0]?.y ?? BOTTOM_Y - liquidH}
      <g
        class="emulsion"
        data-dispersed-fraction={dispersed.toFixed(4)}
        data-dispersed-volume-l={vessel.emulsion.dispersed_volume_l.toExponential(3)}
        data-emulsion-half-life-s={vessel.emulsion.half_life_seconds.toFixed(2)}
        data-drop-count={dropCount}
        aria-label={t("{percent}% of {material} dispersed as droplets, half of it back in {seconds} s", {
          percent: Math.round(dispersed * 100),
          material: t(vessel.emulsion.material),
          seconds: formatReading(vessel.emulsion.half_life_seconds, 0),
        })}
      >
        {#each Array.from({ length: dropCount }, (_, i) => i) as i (i)}
          <circle
            class="emulsion-drop"
            cx={INNER_X + dropR + (INNER_W - 2 * dropR) * scatter(i)}
            cy={carrierTop + dropR + Math.max(0, BOTTOM_Y - carrierTop - 2 * dropR) * scatter(i, 1)}
            r={dropR}
          />
        {/each}
      </g>
    {/if}
    {#if emulsionAnimation && paintedLayers[0]}
      {@const { beforeL, afterL, progress, oil } = emulsionAnimation}
      {@const separating = beforeL > afterL}
      {@const moved = Math.abs(beforeL - afterL)}
      {@const count = Math.min(20, Math.max(1, Math.ceil(moved / .0018)))}
      {@const carrier = paintedLayers[0]}
      {#key emulsionFrame?.at}
      <g class="emulsion-transfer"
        data-emulsion-direction={separating ? "separating" : "dispersing"}
        data-transferred-l={moved.toExponential(3)}
        data-emulsion-progress={progress.toFixed(3)}
        style={`--emulsion-colour:${rgb(oil.srgb)}`} aria-hidden="true">
        {#each Array.from({ length: count }, (_, i) => i) as i (i)}
          {@const r = Math.min(carrier.h * .13, Math.min(3.2, Math.cbrt(moved / count / 2e-6)) * (.68 + .64 * scatter(i, 2)))}
          {@const travel = separating ? 1 - progress : progress}
          {@const depth = (carrier.h - 2 * r) * (.2 + .75 * scatter(i, 1))}
          {@const x = INNER_X + r + (INNER_W - 2 * r) * (.14 + .72 * scatter(i))}
          <circle class="transferred-oil-drop"
            cx={x + (scatter(i, 3) - .5) * 7 * Math.sin(Math.PI * travel)}
            cy={carrier.y + (r + depth) * travel} {r}
            opacity={Math.min(1, travel * 3.8)} />
        {/each}
      </g>
      {/key}
    {/if}

    {#if vessel.curds && vessel.liquid && liquidH > 0}
      {@const curdCount = Math.max(4, Math.round(4 + vessel.curds.separation_progress * 16))}
      <g class="milk-curds" class:forming={active("curdle", effectWindowMs("curdle"))}>
        <title>{t("soft curds with {mass} g modeled aggregate solids separated from {material}", {
          mass: vessel.curds.solids_mass_g.toFixed(2),
          material: t(vessel.curds.material),
        })}</title>
        {#each Array.from({ length: curdCount }, (_, i) => i) as i (i)}
          <ellipse
            cx={INNER_X + 4 + ((i * 13) % Math.max(8, INNER_W - 8))}
            cy={BOTTOM_Y - 3 - ((i * 7) % Math.max(5, liquidH * 0.62))}
            rx={1.8 + (i % 3) * 0.65}
            ry={1.0 + (i % 2) * 0.5}
            fill={rgb(vessel.curds.srgb)}
          />
        {/each}
      </g>
    {/if}

    {#if vessel.foam && foamH > 0}
      {@const foamY = BOTTOM_Y - liquidH - foamH}
      {@const foamBottom = BOTTOM_Y - liquidH}
      {@const foamHalfLife = foamEffect?.foam?.halfLifeSeconds}
      {@const foamFill = Math.min(1, vessel.foam.volume_liters / FULL_AT_L)}
      {@const crownSections = Math.round(5 + INNER_W / 12)}
      {@const crownWidth = INNER_W / crownSections}
      {@const crest = Math.min(foamH * 0.26, 2.5 + 6 * foamFill)}
      {@const cells = Math.round(4 + Math.sqrt(foamFill) * 64)}
      {@const churn = Math.min(4, Math.max(0.55, (foamHalfLife ?? 6) / 3))}
      {#key `${foamH}:${foamEffect?.at ?? ""}`}
        <g
          class="foam-state"
          class:changing={foamEffect !== undefined}
          data-foam-half-life-s={foamHalfLife?.toFixed(2)}
          data-foam-height-cm={vessel.foam.height_cm}
          data-foam-volume-l={vessel.foam.volume_liters}
          style={`transform-origin:50px ${foamBottom}px;--foam-start-scale:${foamStartScale};--foam-colour:${rgb(foamColour)}`}
          aria-label={foamHalfLife === undefined ? undefined : t("modeled foam half-life: {seconds} s", {
            seconds: formatReading(foamHalfLife, 1),
          })}
        >
          <path
            class="foam-fill"
            fill={`url(#vfoam-${vessel.id})`}
            d={`M${INNER_X} ${foamBottom} V${foamY}
              ${Array.from({ length: crownSections }, (_, i) =>
                `q${crownWidth / 2} ${-crest * (0.25 + 0.75 * scatter(i, 2))} ${crownWidth} 0`,
              ).join(" ")} V${foamBottom} Z`}
          >
            <title>{t("modeled {colour} foam: {height} cm high", {
              colour: t(vessel.foam.colour_word ?? "colourless"),
              height: vessel.foam.height_cm.toFixed(1),
            })}{foamHalfLife === undefined ? "" : ` · ${t("half-life {seconds} s", { seconds: formatReading(foamHalfLife, 1) })}`}</title>
          </path>
          {#each Array.from({ length: cells }, (_, i) => i) as i (i)}
            {@const up = scatter(i, 1)}
            {@const r = Math.min(foamH * 0.36, (1.05 + foamFill * 1.65) * (0.55 + (1 - up) * 1.25))}
            <circle
              class="foam-cell"
              cx={INNER_X + r + scatter(i) * Math.max(0, INNER_W - 2 * r)}
              cy={foamY + r + up * Math.max(0, foamH - 2 * r)}
              {r}
              style={`--pop-period:${(churn * (0.7 + scatter(i, 2) * 0.8)).toFixed(2)}s;--pop-delay:${(-scatter(i, 3) * churn).toFixed(2)}s`}
            />
          {/each}
          {#each Array.from({ length: crownSections + 3 }, (_, i) => i) as i (i)}
            {@const r = Math.min(foamH * 0.38, (1.3 + foamFill * 2.1) * (0.7 + scatter(i, 4) * 0.7))}
            <circle
              class="foam-cell crown"
              cx={INNER_X + r + (i + 0.25 + scatter(i, 5) * 0.5) / (crownSections + 3) * Math.max(0, INNER_W - 2 * r)}
              cy={foamY + r * (0.24 + 0.43 * scatter(i, 6))}
              {r}
              style={`--pop-period:${(churn * (0.9 + scatter(i, 6) * 0.7)).toFixed(2)}s;--pop-delay:${(-scatter(i, 7) * churn).toFixed(2)}s`}
            />
          {/each}
        </g>
      {/key}
    {/if}

    <!-- GUI-131. `chains-slide-networks-do-not` is ABOUT the difference
         between a thermoplastic that softens and a thermoset that does
         not, and the bench drew the same heated block for both. So what
         is drawn is the STRUCTURE, because the structure is the reason:
         loose chains free to slide past one another, or a cross-linked
         network that cannot.

         It hangs off the VESSEL and not off a scene object, which is the
         second half of the same bug. The first draft anchored it to
         `bulk_objects` and covered exactly one of the two materials — the
         engine files the thermoset as a bulk object and the thermoplastic
         as a solid, so the one that actually softens drew nothing and the
         lesson stayed invisible one layer down. Effects are already keyed
         by vessel, so the vessel is the honest anchor, and the material
         is named in the label rather than inferred from the scene. -->
    {#if polymerEffect?.polymer}
      {@const poly = polymerEffect.polymer}
      {@const polyW = INNER_W * 0.46}
      {@const polyX = INNER_X + (INNER_W - polyW) / 2}
      {@const polyY = BOTTOM_Y - 12}
      {@const strands = 3}
      <g
        class="polymer-state"
        class:softened={poly.state === "softened"}
        class:charred={poly.state === "charred"}
        class:network={poly.crossLinked}
        data-polymer-state={poly.state}
        data-polymer-over-k={poly.overK.toFixed(1)}
        style={`--slide:${(polyW * 0.16).toFixed(2)}px`}
        aria-label={poly.state === "softened"
          ? t("{material} softened at {temperature} K, {over} K past its softening point; cooling sets it in the new shape", {
              material: t(poly.material),
              temperature: formatReading(poly.temperatureK, 1),
              over: formatReading(Math.max(0, poly.overK), 1),
            })
          : poly.state === "charred"
            ? t("{material} charred at {temperature} K — past decomposition, and this does not undo", {
                material: t(poly.material),
                temperature: formatReading(poly.temperatureK, 1),
              })
            : t("{material} held its shape at {temperature} K; its wall is {threshold} K", {
                material: t(poly.material),
                temperature: formatReading(poly.temperatureK, 1),
                threshold: formatReading(poly.thresholdK, 1),
              })}
      >
        {#if poly.crossLinked}
          <!-- A network: the strands are tied to each other, so nothing
               slides. The cross-links ARE the explanation. -->
          {#each Array.from({ length: strands }, (_, k) => k) as k (k)}
            <line
              class="polymer-strand"
              x1={polyX}
              x2={polyX + polyW}
              y1={polyY + k * 2.2}
              y2={polyY + k * 2.2}
            />
          {/each}
          {#each Array.from({ length: Math.max(3, Math.round(polyW / 5)) }, (_, k) => k) as k (k)}
            <line
              class="polymer-link"
              x1={polyX + 2 + k * 5}
              x2={polyX + 2 + k * 5}
              y1={polyY}
              y2={polyY + (strands - 1) * 2.2}
            />
          {/each}
        {:else}
          <!-- Chains: free to slide, and they do once the wall is past.
               Each one gets its own phase so they move relative to one
               another — sliding together would be the network's picture
               drawn with the chains' line work. -->
          {#each Array.from({ length: strands }, (_, k) => k) as k (k)}
            <path
              class="polymer-strand chain"
              style={`--phase:${(k * 0.37).toFixed(2)}s`}
              d={`M ${polyX} ${polyY + k * 2.2}
                  q ${polyW / 6} -1.4 ${polyW / 3} 0
                  t ${polyW / 3} 0
                  t ${polyW / 3} 0`}
            />
          {/each}
        {/if}
      </g>
    {/if}

    {#if vessel.surface_particles && vessel.liquid && liquidH > 0}
      {@const particleCount = Math.max(5, Math.round(5 + vessel.surface_particles.coverage_fraction * 20))}
      <g
        class="surface-particles"
        class:spreading={active("surface-spread", effectWindowMs("surface-spread"))}
        style={`transform-origin:50px ${BOTTOM_Y - liquidH}px`}
      >
        <title>{t("modeled floating {material}; central clearing {percent}%", {
          material: t(vessel.surface_particles.material),
          percent: Math.round(vessel.surface_particles.cleared_fraction * 100),
        })}</title>
        {#each Array.from({ length: particleCount }, (_, i) => i) as i (i)}
          <circle
            class="surface-particle"
            cx={surfaceParticleX(i, particleCount, vessel.surface_particles.cleared_fraction)}
            cy={BOTTOM_Y - liquidH - 0.8 - (i % 3) * 0.55}
            r={0.65 + (i % 2) * 0.25}
          />
        {/each}
      </g>
    {/if}

    {#if vessel.surface_colours && vessel.surface_colours.length > 0 && vessel.liquid && liquidH > 0}
      <g
        class="surface-colours"
        class:spreading={active("magic-milk", effectWindowMs("magic-milk"))}
        style={`transform-origin:50px ${BOTTOM_Y - liquidH}px`}
      >
        <title>{t("modeled food-colour drops and streaks on the milk surface")}</title>
        {#each vessel.surface_colours as spot, i (`${spot.material}-${i}`)}
          {@const spotX = surfaceColourX(i, vessel.surface_colours.length, spot.spread_fraction)}
          {@const surfaceY = BOTTOM_Y - liquidH - 1.2 + (i % 2) * 0.7}
          {@const streak = 3 + spot.spread_fraction * (18 + (i % 3) * 3)}
          <path
            class="surface-colour-streak"
            style={`--spot-colour:${rgb(spot.srgb)}`}
            d={`M 50 ${surfaceY} Q ${50 + (i % 2 === 0 ? -5 : 5)} ${surfaceY + 2.5}, ${spotX} ${surfaceY + (i % 3 - 1) * 1.8}`}
            pathLength={Math.max(1, streak)}
          />
          <ellipse
            class="surface-colour-drop"
            style={`--spot-colour:${rgb(spot.srgb)};--spot-x:${spotX}px`}
            cx={spotX}
            cy={surfaceY}
            rx={1.8 + spot.relative_amount * 1.5 + spot.spread_fraction * 2.2}
            ry={1.1 + spot.relative_amount * 0.8}
          />
        {/each}
      </g>
    {/if}

    {#each (vessel.bulk_objects ?? []).slice(0, 3) as object, i (object.recipe_id)}
      {@const objectWidth = Math.min(INNER_W * 0.52, 13 + Math.sqrt(Math.max(0, object.amount_g)) * 2.2)}
      {@const objectX = INNER_X + 4 + i * Math.min(12, (INNER_W - objectWidth - 8) / 2)}
      {@const objectY = object.position === "floating" && liquidH > 0
        ? BOTTOM_Y - liquidH - 3
        : BOTTOM_Y - 7 - i * 2}
      <rect
        class="bulk-object"
        class:floating={object.position === "floating"}
        x={objectX}
        y={objectY}
        width={objectWidth}
        height="7"
        rx="3.5"
        fill={rgb(object.srgb)}
      >
        <title>{t(object.material)} · {object.bulk_density_g_per_ml.toPrecision(3)} g/mL · {t(object.position)}</title>
      </rect>
      {#each (vessel.coatings ?? []).filter((coating) => coating.recipe_id === object.recipe_id) as coating (coating.kind)}
        <rect
          class="persistent-coating"
          class:paint={coating.kind === "paint"}
          class:passive={coating.kind === "passive_film"}
          x={objectX - 1}
          y={objectY - 1}
          width={objectWidth + 2}
          height="9"
          rx="4.5"
          fill="none"
        >
          <title>{t(coating.words)}</title>
        </rect>
      {/each}
    {/each}

    {#each (vessel.material_objects ?? []).slice(0, 3) as object, i (`${object.recipe_id}-${i}`)}
      {@const objectWidth = Math.min(INNER_W * 0.58, 14 + Math.sqrt(Math.max(0, object.mass_g)) * 2.4)}
      <ellipse
        class="prepared-object"
        cx={INNER_X + INNER_W / 2 + (i - 1) * 9}
        cy={BOTTOM_Y - 9 - i * 3}
        rx={objectWidth / 2}
        ry={6}
        fill={`color-mix(in srgb, #d7b36a ${Math.round((1 - object.browned_fraction) * 100)}%, #704321)`}
      >
        <title>{t(object.material)} · {object.mass_g.toFixed(2)} g · {Math.round(object.browned_fraction * 100)}% {t("browned")}</title>
      </ellipse>
      {#if object.osmosis && Math.abs(object.osmosis.water_moles) > 1e-15}
        {@const intoObject = object.osmosis.direction === "into_object"}
        <g
          class="osmosis-readout"
          role="img"
          aria-label={`${t("cumulative modeled water transfer")} · ${Math.abs(object.osmosis.mass_change_g).toFixed(3)} g · ${t(intoObject ? "into object" : "out of object")} · ${t("not object size or final equilibrium")}`}
          data-osmosis-water-moles={object.osmosis.water_moles}
          data-osmosis-mass-change-g={object.osmosis.mass_change_g}
        >
          <path
            class:outward={!intoObject}
            d={intoObject
              ? `M ${INNER_X + 7} ${BOTTOM_Y - 18 - i * 3} h 12 l -3 -3 m 3 3 l -3 3`
              : `M ${INNER_X + 19} ${BOTTOM_Y - 18 - i * 3} h -12 l 3 -3 m -3 3 l 3 3`}
          />
          <text x={INNER_X + 4} y={BOTTOM_Y - 22 - i * 3}>
            {intoObject ? "+" : "−"}{Math.abs(object.osmosis.mass_change_g).toFixed(2)} g H₂O
          </text>
          <title>{t("cumulative modeled water transfer")} · {t(object.osmosis.basis)}</title>
        </g>
      {/if}
    {/each}

    {#if vessel.soap_scum && vessel.soap_scum.aggregate_mass_g > 0}
      <path class="soap-scum" d={`M ${INNER_X + 5} ${BOTTOM_Y - 3} q 12 -7 23 0 t 23 0`}>
        <title>{vessel.soap_scum.aggregate_mass_g.toFixed(3)} g {t("soap-scum aggregate")}</title>
      </path>
    {/if}

    {#if vessel.lemon_paper_mark}
      <g class="lemon-paper-mark">
        <rect x={INNER_X + 12} y={BOTTOM_Y - 15} width={INNER_W - 24} height="10" rx="1" />
        <path
          class:browned={vessel.lemon_paper_mark.browned_fraction > 0}
          style={`--mark-opacity:${Math.max(0.12, vessel.lemon_paper_mark.browned_fraction)}`}
          d={`M ${INNER_X + 18} ${BOTTOM_Y - 10} q 8 -4 15 0 t 15 0`}
        >
          <title>{vessel.lemon_paper_mark.dry ? t("dry lemon mark") : t("wet lemon mark")} · {Math.round(vessel.lemon_paper_mark.browned_fraction * 100)}% {t("brown")}</title>
        </path>
      </g>
    {/if}

    {#each phaseBeds as effect (effect.at + ":" + effect.phase!.species)}
      {@const phase = effect.phase!}
      {@const layers = phase.bed!}
      {@const height = Math.max(layers.before.h, layers.after.h)}
      <g class="solid-phase-motion"
        data-transition={effect.kind}
        data-phase-species={phase.species}
        data-phase-moles={phase.moles}
        data-before-height={layers.before.h}
        data-after-height={layers.after.h}
        style={`--phase-start-y:${layers.before.y}px;--phase-end-y:${layers.after.y}px;--phase-start-scale:${layers.before.h / height};--phase-end-scale:${layers.after.h / height};--phase-colour:${layers.colour}`}>
        <title>{t(phase.species)} · {t(effect.kind === "freeze" ? "freezing" : "melting")}</title>
        <rect x={INNER_X} y="0" width={INNER_W} {height} fill={layers.colour} />
        {#each [0, 1, 2, 3, 4] as facet (facet)}
          {@const x = INNER_X + INNER_W * (.06 + facet * .19)}
          {@const width = Math.min(INNER_X + INNER_W - x, INNER_W * (.17 + .11 * scatter(facet, 1)))}
          <path class="phase-facet" d={`M ${x} ${height} L ${x + width * .36} ${height * (.07 + .3 * scatter(facet, 2))} L ${x + width} ${height * (.67 + .3 * scatter(facet, 3))} Z`} />
        {/each}
      </g>
    {/each}

    {#if solidH > 0}
      {#each shownSolids as solid, i (solid.species)}
        {@const layer = shownSolidLayers[i]!}
        {@const oxide = persistentCorrosionReadouts.find((progress) => progress.metal === solid.species)}
        {@const adsorption = persistentAdsorptionReadouts.find((progress) => progress.sorbent === solid.species)}
        <rect
          class="scene-solid"
          class:phase-covered={phaseBeds.some((effect) => effect.phase?.species === solid.species)}
          x={INNER_X}
          y={layer.y}
          width={INNER_W}
          height={layer.h}
          fill={rgb(solid.srgb)}
          class:metallic={solid.metallic}
          data-species={solid.species}
          data-moles={solid.moles.toFixed(6)}
          data-srgb={solid.srgb.join(",")}
        >
          <title>{t(solid.colour_word)} {t(solid.name)} · {t("volume")} {(solidVolume(solid) * 1000).toPrecision(3)} mL</title>
        </rect>
        {#if oxide && oxide.fraction > 0}
          <!-- Schematic relation marker only: opacity follows the core-owned
               fraction of tracked metal in oxide, never physical coverage. -->
          <rect
            class="corrosion-marker"
            x={INNER_X + 1}
            y={layer.y + 1}
            width={INNER_W - 2}
            height={Math.max(1, layer.h - 2)}
            rx="1"
            style={`--corrosion-strength:${oxide.visualStrength}`}
            data-corroded-fraction={oxide.fraction.toFixed(4)}
          >
            <title>{t("{percent}% of tracked {metal} is locked in modeled oxide; schematic marker, not surface coverage", { percent: oxide.percent, metal: t(oxide.metal) })}</title>
          </rect>
        {/if}
        {#if corrodeEffect?.corrosion && corrodeEffect.corrosion.species === solid.species}
          <!-- GUI-099 ANIM-5: the extent PR 4 put on the wire, drawn. The
               marker above is the STANDING share of tracked metal in oxide
               and stays; this is the event's own `corroded_fraction`, and
               the number of spots and how strongly they read are both
               functions of it. A verdict with no extent yet draws nothing,
               because a nail set up a second ago has no rust on it. -->
          {@const bloom = corrosionBloom(corrodeEffect.corrosion.corrodedFraction ?? 0)}
          {#if bloom.spots > 0}
            <g
              class="corrosion-bloom"
              data-corroded-fraction={(corrodeEffect.corrosion.corrodedFraction ?? 0).toFixed(4)}
              data-corroded-moles={(corrodeEffect.corrosion.corrodedMoles ?? 0).toExponential(3)}
              data-bloom-spots={bloom.spots}
              data-bloom-strength={bloom.strength.toFixed(3)}
              aria-label={t("{percent}% of the {metal} has gone to oxide: {moles} mol", {
                percent: Math.round((corrodeEffect.corrosion.corrodedFraction ?? 0) * 100),
                metal: t(solid.name),
                moles: formatReading(corrodeEffect.corrosion.corrodedMoles ?? 0, 4),
              })}
            >
              {#each Array.from({ length: bloom.spots }, (_, k) => k) as k (k)}
                <circle
                  cx={INNER_X + 4 + ((k * 19) % Math.max(1, INNER_W - 8))}
                  cy={layer.y + 1 + ((k * 7) % Math.max(1, Math.round(Math.max(1, layer.h - 2))))}
                  r={0.7 + bloom.strength * 1.3}
                  style={`opacity:${bloom.strength.toFixed(3)};animation-delay:${(k * 0.14).toFixed(2)}s`}
                />
              {/each}
            </g>
          {/if}
        {/if}
        {#if adsorption && adsorption.loading_mg_per_g != null}
          <!-- A narrow capacity gauge, not dye-painted charcoal: height is
               loading/q_max and deliberately claims no pore or surface map. -->
          <rect
            class="adsorption-marker"
            x={INNER_X + 2}
            y={layer.y + layer.h * (1 - adsorption.loadingFraction)}
            width="3"
            height={Math.max(1, layer.h * adsorption.loadingFraction)}
            rx="1"
            data-loading-fraction={adsorption.loadingFraction.toFixed(4)}
            data-loading-mg-per-g={adsorption.loading_mg_per_g.toFixed(2)}
          >
            <title>{t("equilibrium loading toward the nominal Langmuir capacity; schematic gauge, not pore or surface coverage")}</title>
          </rect>
        {/if}
      {/each}
      <!-- A lit rim on top of the deposit, so it reads as a settled layer
           with a surface rather than a painted band. -->
      <line
        class="solid-rim"
        class:phase-covered={phaseBeds.length > 0}
        x1={INNER_X + 2}
        x2={INNER_X + INNER_W - 2}
        y1={BOTTOM_Y - solidH}
        y2={BOTTOM_Y - solidH}
      />
      {#if vessel.liquid && liquidH > 0 && vessel.liquid.cloudiness > 0.01}
        <!-- GUI-118: the suspension wash above is painted before the
             deposit, so a milky vessel used to show its settled solid in
             full colour through cloudy liquid. Light leaving the deposit
             crosses the same suspension the engine already computed, so
             the same `cloudiness` is applied again over the deposit band
             — the band is veiled exactly once, no other layer twice. -->
        <rect
          class="turbidity-veil"
          x={INNER_X}
          y={Math.max(BOTTOM_Y - liquidH, BOTTOM_Y - solidH)}
          width={INNER_W}
          height={Math.max(0, Math.min(solidH, liquidH))}
          fill={cloudFill}
          opacity={0.85 * vessel.liquid.cloudiness}
          data-veils-deposit="true"
          data-cloudiness={vessel.liquid.cloudiness.toFixed(4)}
        />
      {/if}
    {/if}

    {#if gelSetEffect?.gelSet && gelSetEffect.magnitude > 0}
      <!-- GUI-099 ANIM-9, KID-14: the sol→gel STEP, which is the thing a
           learner is watching for and the one thing the stage never drew.
           The standing body below is the scene's; this front sweeps from
           the height the gel had to the height it now has, and both
           endpoints are engine numbers. A gel that was already set and
           did not move this step draws nothing. -->
      {@const setting = gelSetEffect.gelSet}
      {@const fromH = Math.max(12, Math.max(liquidH, solidH) * (0.45 + 0.45 * setting.fromGelledFraction))}
      {@const toH = Math.max(12, Math.max(liquidH, solidH) * (0.45 + 0.45 * setting.toGelledFraction))}
      <g
        class="gel-setting"
        data-gel-from-fraction={setting.fromGelledFraction.toFixed(4)}
        data-gel-to-fraction={setting.toGelledFraction.toFixed(4)}
        data-gel-step={gelSetEffect.magnitude.toFixed(4)}
        data-polymer-grams={setting.polymerGrams.toFixed(3)}
        data-crosslinker-moles={setting.crosslinkerMoles.toExponential(3)}
        style={`--gel-from-y:${(BOTTOM_Y - fromH).toFixed(2)}px;--gel-to-y:${(BOTTOM_Y - toH).toFixed(2)}px`}
        aria-label={t("gelling from {from}% to {to}% of the polymer", {
          from: Math.round(setting.fromGelledFraction * 100),
          to: Math.round(setting.toGelledFraction * 100),
        })}
      >
        <line class="gel-front" x1={INNER_X + 3} x2={INNER_X + INNER_W - 3} y1="0" y2="0" />
      </g>
    {/if}
    {#if vessel.gel && vessel.gel.gelled_fraction > 0}
      {@const gelStrength = Math.min(1, Math.max(0, vessel.gel.gelled_fraction))}
      {@const gelHeight = Math.max(12, Math.max(liquidH, solidH) * (0.45 + 0.45 * gelStrength))}
      <g class="gel-body" style={`--gel-opacity:${0.16 + gelStrength * 0.28}`}>
        <path
          d={`M ${INNER_X + 4} ${BOTTOM_Y - 3} C ${INNER_X + 10} ${BOTTOM_Y - gelHeight}, ${INNER_X + INNER_W - 10} ${BOTTOM_Y - gelHeight}, ${INNER_X + INNER_W - 4} ${BOTTOM_Y - 3} Z`}
        >
          <title>{t("translucent cohesive gel")} · {Math.round(vessel.gel.gelled_fraction * 100)}% {t("of polymer gelled")}</title>
        </path>
        <path class="gel-strand" d={`M ${INNER_X + 10} ${BOTTOM_Y - 9} Q 50 ${BOTTOM_Y - gelHeight - 2} ${INNER_X + INNER_W - 10} ${BOTTOM_Y - 9}`} aria-hidden="true" />
      </g>
    {/if}

    {#if incandescent}
      <!-- GUI-099 red heat: above ~800 K the contents glow in the visible,
           and the colour is a function of temperature alone (the blackbody
           locus) — dull red at 900 K, amber near 2000 K, near-white above
           3500 K. Nothing here is a constant: both the colour and the
           strength come from `vessel.temperature_k`. -->
      {@const glowRgb = `rgb(${incandescent.rgb[0]} ${incandescent.rgb[1]} ${incandescent.rgb[2]})`}
      {@const glowH = Math.max(solidH, liquidH, 8)}
      <rect
        class="incandescence"
        x={INNER_X}
        y={BOTTOM_Y - glowH}
        width={INNER_W}
        height={glowH}
        data-incandescence-k={vessel.temperature_k.toFixed(1)}
        data-incandescence-fraction={incandescent.fraction.toFixed(3)}
        data-incandescence-rgb={incandescent.rgb.join(",")}
        style={`fill:${glowRgb};opacity:${(0.3 + incandescent.fraction * 0.6).toFixed(3)}`}
      >
        <title>{t("glowing at {temperature} K", { temperature: Math.round(vessel.temperature_k) })}</title>
      </rect>
    {/if}
    </g>

    {#if vessel.foam && foamOverflow > 0 && !sealed}
      {@const spillScale = foamSpillScale(foamOverflow, FULL_AT_L)}
      {@const spillWidth = 2.8 + spillScale * 5.2}
      {@const rimY = geom.rimY}
      {@const distanceToBench = FOOTING_Y - rimY}
      {@const fall = Math.min(distanceToBench, 8 + spillScale * 165)}
      {@const travelSeconds = .42 + Math.sqrt(Math.max(0, fall)) * .089}
      {#key foamEffect?.at}
      <g
        class="foam-overflow"
        class:flowing={foamEffect !== undefined}
        aria-hidden="true"
        data-foam-overflow-l={foamOverflow}
        data-foam-spill-reaches-bench={fall >= distanceToBench}
        style={`--spill-width:${spillWidth}px;--foam-colour:${rgb(foamColour)}`}
      >
        <ellipse class="foam-spill-cap" cx="50" cy={rimY - 0.5} rx={50 - geom.rimInset + spillWidth * 0.26} ry={0.75 + spillWidth * 0.31} />
        {#each [-1, 1] as side (side)}
          {@const mouthEdge = 50 + side * (50 - geom.rimInset)}
          {@const shoulder = Math.max(0, geom.rimInset - INNER_X)}
          {@const outward = Math.min(side < 0 ? mouthEdge - 3 : 97 - mouthEdge, shoulder + 6 + 13 * spillScale)}
          {@const endX = mouthEdge + side * outward * .8}
          {@const curve = `M${mouthEdge - side * spillWidth * 0.65} ${rimY - 0.7}
            C${mouthEdge + side * outward * 0.46} ${rimY - 3.2}
            ${mouthEdge + side * outward * 0.9} ${rimY + fall * 0.22}
            ${endX} ${rimY + fall}
            `}
          {#if fall >= distanceToBench}
            {@const poolWidth = 5 + spillScale * 11}
            <g transform={`translate(${endX} ${FOOTING_Y})`}>
              <ellipse class="foam-pool" rx={poolWidth} ry={poolWidth * .25} />
              <ellipse class="foam-pool" cx={side * poolWidth * .5} cy={poolWidth * .12} rx={poolWidth * .65} ry={poolWidth * .18} />
            </g>
          {/if}
          <path class="foam-spill-edge" d={curve} pathLength="1" />
          <path class="foam-spill-flow" d={curve} pathLength="1" />
          {#if foamEffect}
            {#each Array.from({ length: Math.round(2 + 5 * spillScale) }, (_, i) => i) as i (i)}
              {@const begins = 1.03 + i * travelSeconds / 7}
              <circle class="foam-runoff" r={(.65 + spillScale * 1.7) * (.52 + scatter(i, 2))}
                style={`--run-delay:${begins}s;--run-duration:${travelSeconds}s`}>
                <animateMotion use:startFoamParticle={begins} path={curve} dur={`${travelSeconds}s`} begin="indefinite" repeatCount="indefinite"
                  calcMode="spline" keyTimes="0;1" keyPoints="0;1" keySplines=".54 0 1 .68" />
              </circle>
            {/each}
          {/if}
        {/each}
      </g>
      {/key}
    {/if}

    {#if visibleTool}
      <DeployedApparatus
        tool={visibleTool}
        working={apparatusOperating || electrolysisEffect !== undefined}
        values={apparatusValues}
        {electrodes}
        effect={visibleTool === "stir"
          ? stirEffect
          : visibleTool === "heat" || visibleTool === "cool"
            ? thermalEffect
            : visibleTool === "regulate"
            ? pressureControlEffect
              : visibleTool === "sweep"
              ? sweepEffect
              : visibleTool === "irradiate"
                ? irradiationEffect
                : visibleTool === "electrolyse"
                  ? electrolysisEffect
                  : undefined}
        surfaceY={BOTTOM_Y - Math.max(liquidH, 4)}
      />
      <!-- The naming of what is drawn above, on top of the drawing. The
           panel used to print it as a row of chips in a column beside the
           stage; the parts are here, so the labels are too. -->
      {#if visibleTool === deployedTool && drawnOnStage(visibleTool)}
        <ApparatusAssembly tool={visibleTool} values={apparatusValues} />
      {/if}
    {/if}

    <!-- State-driven effects: every one traces to a computed number. -->
    {#if !deployedTool && thermalEffect?.thermal?.heating && thermalEffect.thermal.deliveredJ > 0}
      <g class="heater" aria-hidden="true"
        style={`--heat-duration:${1.8 - thermalEffect.magnitude * .8}s;--heat-opacity:${.25 + thermalEffect.magnitude * .65}`}>
        <rect x="25" y="130" width="50" height="7" rx="2" />
        {#each [35, 50, 65] as x, i (x)}
          <path class="heat-wave" d={`M ${x} 128 q -4 -5 0 -10 q 4 -5 0 -10`} style={`animation-delay:${i * 0.18}s`} />
        {/each}
      </g>
    {/if}
    {#if burning && ignitionFallbackVisible}
      {@const flameMagnitude = mag("ignite", effectWindowMs("ignite"))}
      {@const flameScale = 0.42 + flameMagnitude * 0.88}
      {@const flameDuration = 0.48 - flameMagnitude * 0.25}
      <g
        class="flame"
        aria-hidden="true"
        data-flame-energy-j={ignitionEffect?.unit === "J" ? (ignitionEffect.reading ?? 0).toExponential(3) : "unquantified"}
        data-flame-scale={flameScale.toFixed(3)}
        style={`--flame-duration:${flameDuration}s;transform-origin:50px 20px;transform:scale(${flameScale})`}
      >
        <path class="outer" d="M 50 -2 Q 42 12 47 20 Q 50 25 53 20 Q 58 12 50 -2 Z"
          style={latestFlameColour ? `fill:${latestFlameColour};stroke:var(--edge-strong);stroke-width:.55;filter:drop-shadow(0 0 3px ${latestFlameColour})` : ""} />
        <path class="inner" d="M 50 6 Q 46 13 49 18 Q 50 20 51 18 Q 54 13 50 6 Z" />
      </g>
    {/if}
    {#if flameTestEffect}
      {@const testMagnitude = flameTestEffect.magnitude}
      {@const testColour = flameTestEffect.flameColour ?? "var(--hot)"}
      <g class="flame-test-rig" aria-label={t("Bunsen burner flame test")}>
        <ellipse class="burner-foot" cx="18" cy="132" rx="13" ry="3" />
        <path class="burner-base" d="M8 130 Q18 123 28 130 Z" />
        <rect class="burner-barrel" x="14" y="101" width="8" height="27" rx="2" />
        <rect class="burner-collar" x="12" y="113" width="12" height="5" rx="2" />
        <path class="burner-hose" d="M9 128 C2 128 3 117 -2 117" />
        <path class="test-flame" d="M18 99 Q9 89 18 72 Q27 89 18 99 Z" style={`fill:${testColour};filter:drop-shadow(0 0 ${2 + testMagnitude * 4}px ${testColour});--test-flame-rate:${0.52 - testMagnitude * 0.22}s`} />
        <path class="test-flame-core" d="M18 97 Q14 91 18 82 Q22 91 18 97 Z" />
        <path class="wire-handle" d="M96 63 H62 Q50 63 42 73 L25 86" />
        <circle class="wire-loop" cx="21" cy="89" r="5" />
      </g>
    {/if}
    {#if gasTestEffect?.gasTest}
      {@const gasTest = gasTestEffect.gasTest}
      <g
        class="gas-test-rig"
        class:positive={gasTest.positive}
        data-test={gasTest.test}
        aria-label={t("{test}: {result}", {
          test: t(gasTestLabel(gasTest.test)),
          result: t(gasTest.positive ? "positive" : "negative"),
        })}
      >
        {#if gasTest.test === "pop"}
          <path class="test-stick" d="M94 26 L65 18" />
          <path class="test-flame-small" d="M65 18 Q59 13 64 6 Q70 13 65 18Z" />
          {#if gasTest.positive}
            <circle class="pop-wave" cx="54" cy="17" r="8" />
            <text class="result-word" x="54" y="4" text-anchor="middle">{t("pop!")}</text>
          {/if}
        {:else if gasTest.test === "glowing_splint"}
          <path class="test-stick" d="M94 17 L55 17" />
          <circle class="ember" cx="55" cy="17" r="3" />
          {#if gasTest.positive}<path class="relit-flame" d="M55 14 Q48 7 55 -2 Q62 7 55 14Z" />{/if}
        {:else if gasTest.test === "limewater"}
          <path class="delivery-tube" d="M50 8 Q82 -1 86 24 V55" />
          <path class="gas-test-tube" d="M76 30 V73 Q76 82 86 82 Q96 82 96 73 V30" />
          <path class="limewater-fill" class:milky={gasTest.positive} d="M78 56 H94 V73 Q94 79 86 79 Q78 79 78 73Z" />
          {#if gasTest.positive}
            {#each [[82, 62], [88, 66], [84, 72], [91, 75], [90, 59]] as point, i (i)}
              <circle class="lime-particle" cx={point[0]} cy={point[1]} r="1.3" style={`animation-delay:${i * .12}s`} />
            {/each}
          {/if}
        {:else if gasTest.test === "damp_litmus"}
          <path class="forceps" d="M94 14 L61 30 M94 21 L61 33" />
          <path class="litmus-strip" class:changed={gasTest.positive} d="M58 27 L45 31 L48 41 L61 35Z" />
          <path class="water-drop" d="M52 25 Q48 20 52 16 Q56 20 52 25Z" />
        {/if}
        <g class="gas-test-result">
          <rect x="54" y="86" width="43" height="12" rx="5" />
          <circle cx="61" cy="92" r="3" />
          <text x="66" y="94">{t(gasTest.positive ? "positive" : "negative")}</text>
        </g>
        <title>{engineText(gasTest.notes)}</title>
      </g>
    {/if}
    {#if waftEffect?.waft}
      <g
        class="waft-rig"
        aria-label={t("safe waft at vessel v{vessel}: {result}", {
          vessel: vessel.id + 1,
          result: waftEffect.waft.notes.length > 0
            ? waftEffect.waft.notes.map((note) => t(note.species)).join(", ")
            : t("no odour detected"),
        })}
      >
        <path class="waft-hand" d="M92 11 Q84 6 76 10 L67 17 Q63 20 66 23 Q69 25 73 22 L78 19 Q73 24 77 27 Q80 29 84 25 L91 19" />
        {#each [0, 1, 2] as current (current)}
          <path class="waft-current" d={`M ${42 + current * 7} 14 Q ${50 + current * 6} ${7 - current * 2} ${63 + current * 5} ${15 + current * 2}`} style={`--waft-delay:${current * .22}s;--waft-strength:${.45 + waftEffect.magnitude * .55}`} />
        {/each}
        <g class="waft-result">
          <rect x="54" y="31" width="43" height={waftEffect.waft.notes.length > 0 ? 12 + Math.min(2, waftEffect.waft.notes.length) * 6 : 16} rx="5" />
          <text class="waft-rule" x="75.5" y="38" text-anchor="middle">{t("waft — never smell directly")}</text>
          {#if waftEffect.waft.notes.length > 0}
            {#each waftEffect.waft.notes.slice(0, 2) as note, i (note.species)}
              <text class="waft-note" x="75.5" y={44 + i * 6} text-anchor="middle">{typesetFormula(t(note.species))}</text>
            {/each}
          {:else}
            <text class="waft-note" x="75.5" y="46" text-anchor="middle">{t("no odour detected")}</text>
          {/if}
        </g>
      </g>
    {/if}
    {#if boiling && liquidH > 0}
      <!-- GUI-099 rolling boil. The gate is the engine's own plateau
           (`state_changed.at`), not 368 K; the bubble count, size and tempo
           follow the moles of vapour that same step actually made. -->
      {@const boilCount = Math.max(4, Math.round(4 + vapourMag * 14))}
      {@const boilRadius = 1.3 + vapourMag * 2.1}
      {@const boilPeriod = Math.max(0.5, 1.5 - vapourMag * 0.95)}
      <g
        class="rolling-boil"
        data-boiling-k={boilingK.toFixed(2)}
        data-vapour-moles={vapourMoles.toExponential(3)}
        data-vapour-intensity={vapourMag.toFixed(3)}
        aria-label={t("rolling boil at {temperature} °C, {moles} mol of vapour", {
          temperature: formatReading(boilingK - 273.15, 1),
          moles: formatReading(vapourMoles, 3),
        })}
      >
        {#each Array.from({ length: boilCount }, (_, i) => i) as i (i)}
          <circle
            class="boil-bubble"
            cx={INNER_X + 4 + ((i * 37) % Math.max(1, INNER_W - 8))}
            cy={BOTTOM_Y - 3}
            r={boilRadius * (0.6 + ((i * 5) % 7) * 0.09)}
            style={`--rise:${Math.max(6, liquidH - 4)}px;animation-duration:${boilPeriod}s;animation-delay:${((i * 0.19) % boilPeriod).toFixed(2)}s`}
          />
        {/each}
        <path
          class="boil-surface"
          d={`M ${INNER_X + 2} ${BOTTOM_Y - liquidH} q ${INNER_W / 4} ${-2 - vapourMag * 3} ${INNER_W / 2} 0 q ${INNER_W / 4} ${2 + vapourMag * 3} ${INNER_W / 2 - 4} 0`}
          style={`--churn:${Math.max(0.35, 0.9 - vapourMag * 0.5)}s`}
        />
      </g>
    {/if}
    {#if steaming}
      <!-- The plume: how many columns there are, how far they climb and how
           opaque they read all follow the same vapour moles. -->
      {@const plumeCount = Math.max(2, Math.round(2 + vapourMag * 4))}
      {@const plumeReach = 12 + vapourMag * 16}
      <g
        class="steam-plume"
        data-vapour-intensity={vapourMag.toFixed(3)}
        data-vapour-moles={vapourMoles.toExponential(3)}
        aria-hidden="true"
      >
        {#each Array.from({ length: plumeCount }, (_, i) => geom.rimInset + (i + 1) / (plumeCount + 1) * (100 - 2 * geom.rimInset)) as x, i (i)}
          <path
            class="steam"
            d={`M ${x} ${geom.rimY} q 3 ${-plumeReach / 2} 0 ${-plumeReach} q -3 ${-plumeReach / 2} 0 ${-plumeReach}`}
            style={`animation-delay:${(i * 0.42).toFixed(2)}s;--steam-opacity:${(0.3 + vapourMag * 0.7).toFixed(2)}`}
          />
        {/each}
      </g>
    {/if}
    {#if frosty || active("freeze", effectWindowMs("freeze"))}
      {@const frostPoints = [[18, 40], [80, 60], [22, 90], [78, 105], [30, 55], [68, 78], [40, 100], [60, 42], [50, 68], [28, 112], [72, 116]]}
      {@const frostCount = Math.round(3 + frostIntensity * 8)}
      <g class="frost" aria-hidden="true" style={`opacity:${0.35 + frostIntensity * 0.65}`}>
        {#each frostPoints.slice(0, frostCount) as [fx = 0, fy = 0], i (i)}
          <path d={`M ${fx} ${fy} l 4 0 M ${fx + 2} ${fy - 2} l 0 4 M ${fx} ${fy - 2} l 4 4 M ${fx} ${fy + 2} l 4 -4`} />
        {/each}
      </g>
    {/if}
    {#if condensation > 0}
      <!-- Exterior dew uses the room-air film estimate. The gas-to-liquid
           event below is a separate transfer inside the vessel. -->
      {@const dropCount = Math.ceil(27 * condensation)}
      {@const growingFrom = Math.min(dropCount - 1, Math.ceil(27 * dewBefore))}
      {@const startY = geom.rimY + (BOTTOM_Y - geom.rimY) * .32}
      <g
        class="condensation"
        clip-path={`url(#vclip-${vessel.id})`}
        aria-hidden="true"
        data-condensation={condensation.toFixed(3)}
        data-surface-k={vessel.temperature_k.toFixed(1)}
        style={`opacity:${.45 + condensation * .55}`}
      >
        {#key dewGain > 0 ? temperatureMotion?.at : 0}
        {#each Array.from({ length: dropCount }, (_, i) => i) as i (i)}
          {@const r = (.55 + condensation * 1.65) * (.73 + .53 * scatter(i, 2))}
          {@const x = INNER_X + r + (INNER_W - 2 * r) * scatter(i)}
          {@const y = startY + (BOTTOM_Y - startY - 5) * scatter(i, 1)}
          {@const growth = dewGain > 0 && i >= growingFrom}
          <g class:dew-growing={growth} style={`--dew-delay:${.6 * scatter(i, 4)}s`}>
            <ellipse class="condensation-drop" cx={x} cy={y} rx={r * .82} ry={r} />
            <ellipse class="condensation-glint" cx={x - r * .19} cy={y - r * .29} rx={r * .24} ry={r * .18} />
          </g>
          {#if growth && i % 4 === 0 && y + r < BOTTOM_Y}
            {@const travel = Math.min(BOTTOM_Y - y - r, condensation * 22)}
            <path class="dew-run" d={`M ${x} ${y} v ${r * 1.7}`}
              style={`--dew-delay:${.68 + .4 * scatter(i, 5)}s;--dew-travel:${travel}px;stroke-width:${r * .9}`} />
          {/if}
        {/each}
        {/key}
      </g>
    {/if}
    {#if condensed?.phase && liquidH > 0}
      {@const amount = condensed.reading ?? 0}
      {@const strength = vapourIntensity(amount)}
      {@const surface = BOTTOM_Y - liquidH}
      {@const headHeight = Math.max(0, surface - geom.rimY)}
      {@const count = Math.ceil(2 + strength * 12)}
      {#key condensed.at}
      <g class="condensing-vapour" clip-path={`url(#vclip-${vessel.id})`}
        data-condensed-moles={amount}
        data-condensation-k={condensed.phase.atK}
        data-condensed-species={condensed.phase.species}
      >
        <title>{t("condensation")} · {formatReading(amount, 4)} mol</title>
        {#each Array.from({ length: count }, (_, i) => i) as i (i)}
          {@const r = Math.min(headHeight * .11, (.75 + 2 * strength) * (.75 + .5 * scatter(i, 2)))}
          {@const x = 50 + (scatter(i) - .5) * (100 - 2 * geom.rimInset) * .68}
          {@const y = geom.rimY + r + headHeight * (.1 + .31 * scatter(i, 1))}
          <ellipse class="condensation-drop condensing-drop" cx={x} cy={y} rx={r * .83} ry={r}
            style={`--condense-fall:${Math.max(0, surface - y - r)}px;--condense-delay:${.9 * scatter(i, 4)}s`} />
        {/each}
      </g>
      {/key}
    {/if}

    <!-- Event-driven transients (GUI-026): each fires only because the
         engine emitted the matching event. -->
    {#if precipitateEffect && liquidH > 0 && precipitateGrains.count > 0}
      <!-- GUI-099 ANIM-2: the count is the moles the engine precipitated;
           the grain radius is the cube root of the volume each grain then
           carries (`moles × molar volume ÷ count`); the colour is the
           species' own `srgb` off the scene row, not a generic grey. -->
      {@const pCount = precipitateGrains.count}
      {@const pRadius = Math.max(0.7, Math.min(3.4, 1.1 * precipitateGrains.radiusScale))}
      {@const product = vessel.solids.find((solid) => solid.species === precipitateEffect.species)}
      {@const colour = precipitateEffect.solid?.colour ?? (product ? rgb(product.srgb) : "var(--cloud)")}
      {#key precipitateEffect.at}
      <g
        class="precipitating"
        clip-path={`url(#vclip-${vessel.id})`}
        data-precipitate-moles={(precipitateEffect.solid?.moles ?? precipitateEffect.reading ?? 0).toExponential(3)}
        data-molar-volume-l={(precipitateEffect.solid?.molarVolumeLPerMol ?? FALLBACK_MOLAR_VOLUME_L).toExponential(3)}
        data-deposit-volume-l={precipitateGrains.particleVolumeL.toExponential(3)}
        data-grain-count={pCount}
        aria-label={t("{moles} mol of {species} coming out of solution", {
          moles: formatReading(precipitateEffect.solid?.moles ?? precipitateEffect.reading ?? 0, 4),
          species: t(precipitateEffect.solid?.name ?? precipitateEffect.species ?? "solid"),
        })}
      >
        {#each Array.from({ length: pCount }, (_, i) => i) as i (i)}
          {@const r = Math.min(liquidH * .18, pRadius * (.7 + .6 * scatter(i, 2)))}
          {@const x = INNER_X + r + scatter(i) * Math.max(0, INNER_W - 2 * r)}
          {@const y = BOTTOM_Y - liquidH + r + liquidH * (.06 + .57 * scatter(i, 1))}
          <circle
            class="falling"
            cx={x}
            cy={y}
            {r}
            style={`--fall:${Math.max(0, BOTTOM_Y - r - y)}px;--drift:${(scatter(i, 3) - .5) * 5}px;--drop-time:${1 + .35 * scatter(i, 4)}s;--drop-delay:${.35 * scatter(i, 5)}s;fill:${colour}`}
          />
        {/each}
      </g>
      {/key}
    {/if}
    {#if settlingEffect?.settling && liquidH > 0}
      {@const strongest = settlingPopulations[0]?.separatedFraction ?? 0}
      {@const seconds = settlingEffect.settling.seconds}
      {@const playback = (settlingEffect.durationMs ?? effectWindowMs("settle")) / 1000}
      {#key settlingEffect.at}
      <g
        class="gravity-settling"
        data-settling-seconds={seconds}
        aria-label={t("gravity settling: {percent}% in {seconds} seconds", {
          percent: Math.round(strongest * 100),
          seconds: seconds.toFixed(1),
        })}
      >
        {#if suspensionDepth > 0}
          <g clip-path={`url(#vclip-${vessel.id})`} aria-hidden="true">
            {#each settlingPopulations as population, populationIndex (populationIndex)}
              {@const count = Math.ceil(population.separatedFraction * 12)}
              {@const travel = Math.min(1, population.distanceM / .04) * suspensionDepth}
              {#each Array.from({ length: count }, (_, i) => i + populationIndex * 12) as index (index)}
                {@const r = Math.min(suspensionDepth * .12, (.75 + Math.min(1.7, population.particleDiameterUm / 85)) * (.68 + .55 * scatter(index, 2)))}
                {@const y = suspensionTop + r + (suspensionDepth - 2 * r) * (.08 + .75 * scatter(index, 1))}
                {@const fall = Math.max(0, Math.min(travel, suspensionFloor - r - y))}
                {@const delay = playback * .10 * scatter(index, 4)}
                <circle
                  class="settling-grain"
                  cx={INNER_X + r + (INNER_W - 2 * r) * scatter(index)}
                  cy={y}
                  {r}
                  fill={population.colour ?? "var(--cloud)"}
                  style={`--settle-distance:${fall}px;--settle-drift:${(scatter(index, 3) - .5) * 2}px;--settle-duration:${playback * .95 - delay}s;--settle-delay:${delay}s`}
                />
              {/each}
            {/each}
          </g>
        {/if}
        <rect class="settling-readout" x={INNER_X + 2} y={BOTTOM_Y - liquidH + 2} width="35" height="9" rx="3" />
        <text x={INNER_X + 19.5} y={BOTTOM_Y - liquidH + 8} text-anchor="middle">↓{Math.round(strongest * 100)}% · {seconds.toFixed(1)} s</text>
      </g>
      {/key}
    {/if}
    {#if now() - splashedAt < 900}
      <g class="splash" aria-hidden="true">
        <ellipse cx="50" cy={BOTTOM_Y - Math.max(liquidH, 4)} rx="6" ry="1.6" />
        <ellipse cx="50" cy={BOTTOM_Y - Math.max(liquidH, 4)} rx="11" ry="2.6" style="animation-delay:0.12s" />
      </g>
    {/if}
    {#if dissolveEffect && liquidH > 0 && dissolveGrains.count > 0}
      {@const dCount = dissolveGrains.count}
      {@const dRadius = Math.max(0.9, Math.min(4, 1.3 * dissolveGrains.radiusScale))}
      {@const colour = grainColour(dissolveEffect) ?? "var(--surface)"}
      {#key dissolveEffect.at}
      <g
        class="dissolving-grains"
        clip-path={`url(#vclip-${vessel.id})`}
        data-dissolve-moles={(dissolveEffect.solid?.moles ?? dissolveEffect.reading ?? 0).toExponential(3)}
        data-molar-volume-l={(dissolveEffect.solid?.molarVolumeLPerMol ?? FALLBACK_MOLAR_VOLUME_L).toExponential(3)}
        data-grain-count={dCount}
        aria-label={t("{moles} mol of {species} going into solution", {
          moles: formatReading(dissolveEffect.solid?.moles ?? dissolveEffect.reading ?? 0, 4),
          species: t(dissolveEffect.solid?.name ?? dissolveEffect.species ?? "solid"),
        })}
      >
        {#each Array.from({ length: dCount }, (_, i) => i) as i (i)}
          {@const r = Math.min(liquidH * .18, dRadius * (.7 + .6 * scatter(i, 2)))}
          {@const x = INNER_X + r + scatter(i) * Math.max(0, INNER_W - 2 * r)}
          {@const y = BOTTOM_Y - r - liquidH * (.06 + .34 * scatter(i, 1))}
          <circle
            class="dissolving"
            cx={x}
            cy={y}
            {r}
            fill={colour}
            style={`--dissolve-drift:${(scatter(i, 3) - .5) * 5}px;--dissolve-time:${.86 + .18 * scatter(i, 4)}s;--dissolve-delay:${.3 * scatter(i, 5)}s`}
          />
        {/each}
      </g>
      {/key}
    {/if}
    {#if absorbEffect && liquidH > 0}
      <!-- GUI-099 ANIM-5: gas crossing INWARD. `gas_evolved` grows bubbles
           and lets them go; this is the same moles arriving from outside,
           so the bubbles sink and shrink into the liquid instead of rising
           out of it. Count and radius both follow the moles absorbed. -->
      {@const aMoles = absorbEffect.reading ?? 0}
      {@const aCount = Math.max(2, Math.round(2 + absorbEffect.magnitude * 6))}
      <g
        class="absorbing"
        data-absorbed-moles={aMoles.toExponential(3)}
        data-absorb-intensity={absorbEffect.magnitude.toFixed(3)}
        data-bubble-count={aCount}
        aria-label={t("{moles} mol of {species} taken back into the liquid", {
          moles: formatReading(aMoles, 4),
          species: t(absorbEffect.species || "gas"),
        })}
      >
        {#each Array.from({ length: aCount }, (_, i) => i) as i (i)}
          <circle
            class="absorb-bubble"
            cx={INNER_X + 6 + ((i * 27) % Math.max(1, INNER_W - 12))}
            cy={BOTTOM_Y - liquidH + 3}
            r={0.9 + absorbEffect.magnitude * 1.3}
            style={`--sink:${Math.max(6, liquidH - 8)}px;animation-delay:${(i * 0.18).toFixed(2)}s`}
          />
        {/each}
      </g>
    {/if}
    {#if supersaturateEffect?.saturation && liquidH > 0}
      <!-- GUI-099 ANIM-5: the engine deliberately refuses to precipitate
           this — that refusal is what makes rock candy possible — so the
           only honest picture is the DISTANCE past the limit. The haze IS
           `dissolved ÷ capacity`, and a solution exactly at saturation
           draws nothing, because it looks like any other solution. -->
      {@const sat = supersaturateEffect.saturation}
      <g
        class="supersaturation"
        data-saturation-ratio={sat.ratio.toFixed(4)}
        data-dissolved-moles={sat.dissolved.toExponential(3)}
        data-capacity-moles={sat.capacity.toExponential(3)}
        data-excess-moles={sat.excessMoles.toExponential(3)}
        data-haze={supersaturateEffect.magnitude.toFixed(3)}
        aria-label={t("{ratio}× saturation: {dissolved} mol dissolved against a limit of {capacity} mol", {
          ratio: formatReading(sat.ratio, 2),
          dissolved: formatReading(sat.dissolved, 4),
          capacity: formatReading(sat.capacity, 4),
        })}
      >
        <rect
          class="saturation-haze"
          x={INNER_X + 1}
          y={BOTTOM_Y - liquidH}
          width={INNER_W - 2}
          height={liquidH}
          style={`opacity:${(0.06 + supersaturateEffect.magnitude * 0.34).toFixed(3)}`}
        />
        <rect class="saturation-readout" x={INNER_X + 2} y={BOTTOM_Y - liquidH + 2} width="26" height="9" rx="3" />
        <text x={INNER_X + 15} y={BOTTOM_Y - liquidH + 8.4} text-anchor="middle">{formatReading(sat.ratio, 2)}×</text>
      </g>
    {/if}
    {#if reactEffect?.reaction && reactEffect.reaction.moles > 0}
      <!-- GUI-099 ANIM-6: the commonest event on the bench, and it drew
           nothing in the vessel. The extent and the elapsed seconds are
           both here because neither alone is the observation: a tenth of
           a mole in one second and over an hour are different results,
           and the ring's tempo is the rate that separates them. -->
      {@const run = reactEffect.reaction}
      {@const period = Math.max(0.5, Math.min(6, 1 / Math.max(0.0001, run.molesPerSecond * 400)))}
      {@const surfaceY = BOTTOM_Y - liquidH}
      {@const readoutY = effervescence > 0
        ? Math.max(2, surfaceY - (run.catalyst ? 29 : 25))
        : liquidH > 14 ? surfaceY + 2 : Math.max(2, surfaceY - 12)}
      <g
        class="reacting"
        data-reaction-moles={run.moles.toExponential(3)}
        data-reaction-seconds={run.seconds.toFixed(2)}
        data-reaction-moles-per-second={run.molesPerSecond.toExponential(3)}
        data-reaction-intensity={reactEffect.magnitude.toFixed(3)}
        data-activation-energy-j-per-mol={run.activationEnergyJPerMol.toExponential(3)}
        data-catalyst={run.catalyst ?? ""}
        aria-label={t("{moles} mol reacted in {seconds} s", {
          moles: formatReading(run.moles, 4),
          seconds: formatReading(run.seconds, 1),
        })}
      >
        <ellipse
          class="reaction-front"
          cx={INNER_X + INNER_W / 2}
          cy={BOTTOM_Y - Math.max(4, liquidH / 2)}
          rx={(INNER_W / 2 - 4) * (0.3 + reactEffect.magnitude * 0.7)}
          ry={Math.max(2, Math.min(9, liquidH / 3)) * (0.3 + reactEffect.magnitude * 0.7)}
          style={`animation-duration:${period.toFixed(2)}s`}
        />
        <rect class="reaction-readout" x={INNER_X + 2} y={readoutY} width={INNER_W - 4} height={run.catalyst ? 13 : 9} rx="3" />
        <text x={INNER_X + INNER_W / 2} y={readoutY + 6.2} text-anchor="middle">
          {formatReading(run.moles, 4)} mol · {formatReading(run.seconds, 1)} s
        </text>
        {#if run.catalyst}
          <text class="reaction-catalyst" x={INNER_X + INNER_W / 2} y={readoutY + 11.2} text-anchor="middle">
            {t("catalyst")}: {t(run.catalyst ?? "")}
          </text>
        {/if}
      </g>
    {/if}
    {#if exothermEffect?.exotherm && exothermEffect.magnitude > 0}
      <!-- GUI-099 ANIM-6: the heat a curated reaction let go. The same
           ramp the heat of mixing uses, because dissolving lye and a
           hand warmer are the same claim about the same quantity. It glows
           around the glass: a wash over the liquid read as its colour. -->
      {@const heat = exothermEffect.exotherm}
      <g
        class="exotherm"
        data-reaction-energy-j={heat.energyJ.toExponential(3)}
        data-exotherm-glow={exothermEffect.magnitude.toFixed(3)}
        aria-label={t("{joules} J released by the reaction", {
          joules: formatReading(heat.energyJ, 0),
        })}
      >
        <rect
          class="exotherm-halo"
          x={INNER_X - 3}
          y={BOTTOM_Y - Math.max(4, liquidH)}
          width={INNER_W + 6}
          height={Math.max(4, liquidH) + 3}
          rx="4"
          style={`opacity:${(0.3 + exothermEffect.magnitude * 0.6).toFixed(3)}`}
        />
      </g>
    {/if}
    {#if neutraliseEffect?.neutralisation && liquidH > 0}
      <!-- GUI-099 ANIM-6: acid met base. The commonest reaction a school
           bench runs, and the only one that used to happen with nothing
           at all against it. The marks are the moles of acidity that
           cancelled, on the same log ramp the gas curtain uses. -->
      {@const cancelled = neutraliseEffect.neutralisation.moles}
      {@const marks = neutralisationMarks(cancelled)}
      {#if marks > 0}
        <g
          class="neutralising"
          data-neutralised-moles={cancelled.toExponential(3)}
          data-neutralisation-marks={marks}
          aria-label={t("{moles} mol of acidity cancelled", { moles: formatReading(cancelled, 4) })}
        >
          {#each Array.from({ length: marks }, (_, i) => i) as i (i)}
            {@const mx = INNER_X + 5 + ((i * 23) % Math.max(1, INNER_W - 10))}
            {@const my = BOTTOM_Y - 5 - ((i * 13) % Math.max(3, Math.round(liquidH * 0.7)))}
            <path
              class="neutralise-mark"
              d={`M ${mx - 2} ${my} L ${mx + 2} ${my} M ${mx} ${my - 2} L ${mx} ${my + 2}`}
              style={`animation-delay:${(i * 0.11).toFixed(2)}s`}
            />
          {/each}
        </g>
      {/if}
    {/if}
    {#if bubbleRideEffect?.bubbleRide && liquidH > 0}
      <!-- GUI-099 ANIM-6, KID-13: the dancing raisin. The engine says how
           much gas has to CLING before the thing goes up, and that number
           is both how many bubbles are drawn on it and how long it takes
           to gather them. An object that floats unaided reports zero and
           draws no bubbles at all, because they are not why it is up. -->
      {@const ride = bubbleRideEffect.bubbleRide}
      {@const lift = bubbleRideLift(ride.objectDensityGPerMl, ride.liquidDensityGPerMl, ride.liftGasFraction)}
      {@const objY = BOTTOM_Y - 8}
      <g
        class="bubble-ride"
        data-lift-gas-fraction={ride.liftGasFraction.toFixed(4)}
        data-object-density-g-per-ml={ride.objectDensityGPerMl.toFixed(4)}
        data-liquid-density-g-per-ml={ride.liquidDensityGPerMl.toFixed(4)}
        data-density-ratio={lift.densityRatio.toFixed(4)}
        data-clinging-bubbles={lift.clingingBubbles}
        data-rise-seconds={lift.riseSeconds.toFixed(2)}
        aria-label={t("{object} needs {percent}% of its own volume in clinging gas to rise", {
          object: t(ride.object),
          percent: Math.round(ride.liftGasFraction * 100),
        })}
      >
        <g
          class="rider"
          style={`--ride-rise:${Math.max(6, liquidH - 12)}px;animation-duration:${lift.riseSeconds.toFixed(2)}s`}
        >
          <ellipse class="rider-body" cx={INNER_X + INNER_W / 2} cy={objY} rx="3.4" ry="2.4" />
          {#each Array.from({ length: lift.clingingBubbles }, (_, i) => i) as i (i)}
            <circle
              class="rider-bubble"
              cx={INNER_X + INNER_W / 2 - 3.2 + ((i * 1.7) % 6.6)}
              cy={objY - 2.6 + ((i * 1.3) % 5.2)}
              r="0.9"
            />
          {/each}
        </g>
      </g>
    {/if}
    {#if solutePartitionEffect?.solutePartition && liquidH > 0}
      <!-- GUI-099 ANIM-7: the solute's split across the two layers, which
           is the whole point of a separating funnel and drew nothing in
           the vessel. The dots always sum to ten, because the solute did
           not go anywhere else — a split that loses one is a picture of a
           leak — and each band is the layer the engine's own volumes drew. -->
      {@const split = soluteSplit(solutePartitionEffect.solutePartition.fractionLower)}
      {@const lowBand = stackedLayers.length > 0 ? stackedLayers[0]! : { y: BOTTOM_Y - liquidH / 2, h: liquidH / 2 }}
      {@const topBand = stackedLayers.length > 1 ? stackedLayers[stackedLayers.length - 1]! : { y: BOTTOM_Y - liquidH, h: liquidH / 2 }}
      <g
        class="solute-partition"
        data-fraction-lower={solutePartitionEffect.solutePartition.fractionLower.toFixed(4)}
        data-lower-dots={split.lower}
        data-upper-dots={split.upper}
        aria-label={t("{percent}% of the {species} sat in the lower layer", {
          percent: Math.round(solutePartitionEffect.solutePartition.fractionLower * 100),
          species: t(solutePartitionEffect.solutePartition.species),
        })}
      >
        {#each Array.from({ length: split.lower }, (_, i) => i) as i (`lower-${i}`)}
          <circle
            class="partition-dot"
            cx={INNER_X + 5 + ((i * 17) % Math.max(1, INNER_W - 10))}
            cy={lowBand.y + 1.5 + ((i * 5) % Math.max(1, lowBand.h - 3))}
            r="1.1"
          />
        {/each}
        {#each Array.from({ length: split.upper }, (_, i) => i) as i (`upper-${i}`)}
          <circle
            class="partition-dot upper"
            cx={INNER_X + 5 + ((i * 13) % Math.max(1, INNER_W - 10))}
            cy={topBand.y + 1.5 + ((i * 5) % Math.max(1, topBand.h - 3))}
            r="1.1"
          />
        {/each}
      </g>
    {/if}
    {#if osmosisEffect?.osmosis}
      <!-- GUI-099 ANIM-7: water crossing a membrane. The SIGN is the whole
           observation — an egg in syrup shrinks and an egg in water swells
           and both arrive as this one event — so the arrows point the way
           the engine's mass change says and the body grows or shrinks by
           its size. -->
      {@const osmo = osmosisEffect.osmosis}
      {@const move = osmoticSwell(osmo.massChangeG)}
      {@const bodyY = BOTTOM_Y - Math.max(9, liquidH / 2)}
      {@const bodyR = 6 + (move.direction === "in" ? move.swell * 4 : -move.swell * 3)}
      <g
        class="osmosis"
        data-mass-change-g={osmo.massChangeG.toFixed(4)}
        data-water-moles={osmo.waterMoles.toExponential(3)}
        data-osmosis-direction={move.direction}
        data-osmosis-swell={move.swell.toFixed(3)}
        aria-label={t("{material} changed by {grams} g as water crossed the membrane", {
          material: t(osmo.material),
          grams: formatReading(osmo.massChangeG, 3),
        })}
      >
        <ellipse
          class="osmotic-body"
          cx={INNER_X + INNER_W / 2}
          cy={bodyY}
          rx={Math.max(2.5, bodyR)}
          ry={Math.max(2, bodyR * 0.82)}
        />
        {#each [-1, 1] as side, i (side)}
          <path
            class="osmotic-arrow"
            d={move.direction === "in"
              ? `M ${INNER_X + INNER_W / 2 + side * 13} ${bodyY} L ${INNER_X + INNER_W / 2 + side * (Math.max(2.5, bodyR) + 2)} ${bodyY}`
              : `M ${INNER_X + INNER_W / 2 + side * (Math.max(2.5, bodyR) + 2)} ${bodyY} L ${INNER_X + INNER_W / 2 + side * 13} ${bodyY}`}
            style={`animation-delay:${(i * 0.4).toFixed(2)}s`}
          />
        {/each}
      </g>
    {/if}
    {#if consumeEffect?.consumption && consumeEffect.consumption.moles > 0}
      <!-- GUI-099 ANIM-8: a ribbon being eaten. Where the engine says what
           is LEFT, the ribbon is drawn at that share and the caption says
           it; where it does not, the ribbon still dissolves at its edge
           but no length is claimed — the event carries an optional
           remainder precisely because "is used up" once reported half a
           magnesium ribbon gone. -->
      {@const eaten = consumeEffect.consumption}
      {@const left = consumptionRemainder(eaten.moles, eaten.remainingMoles)}
      {@const ribbonW = (INNER_W - 16) * (left.knownRemainder ? Math.max(0.06, left.remainingFraction) : 0.6)}
      <g
        class="consuming"
        class:remainder-unknown={!left.knownRemainder}
        data-consumed-moles={eaten.moles.toExponential(3)}
        data-remaining-moles={eaten.remainingMoles === undefined ? "" : eaten.remainingMoles.toExponential(3)}
        data-remaining-fraction={left.knownRemainder ? left.remainingFraction.toFixed(4) : ""}
        data-remainder-known={left.knownRemainder ? "true" : "false"}
        aria-label={left.knownRemainder
          ? t("{moles} mol of {species} used up, {remaining} mol left", {
              moles: formatReading(eaten.moles, 4),
              species: t(eaten.species),
              remaining: formatReading(eaten.remainingMoles ?? 0, 4),
            })
          : t("{moles} mol of {species} used up", {
              moles: formatReading(eaten.moles, 4),
              species: t(eaten.species),
            })}
      >
        <rect
          class="consumed-ribbon"
          x={INNER_X + 8}
          y={BOTTOM_Y - Math.max(6, liquidH / 2)}
          width={Math.max(2, ribbonW)}
          height="3.2"
          rx="1"
        />
        {#each Array.from({ length: 4 }, (_, i) => i) as i (i)}
          <circle
            class="consumed-edge"
            cx={INNER_X + 8 + Math.max(2, ribbonW) + 1.5}
            cy={BOTTOM_Y - Math.max(6, liquidH / 2) + 1.6}
            r={0.7 + consumeEffect.magnitude * 0.8}
            style={`animation-delay:${(i * 0.28).toFixed(2)}s`}
          />
        {/each}
      </g>
    {/if}
    {#if grindEffect?.grind}
      <!-- GUI-099 ANIM-8: the powder itself. The grain radius is the
           `diameter_um` the engine actually ground to, so grinding twice
           draws visibly finer powder; the count follows the area that
           exposed, which is what a heterogeneous rate would later see. -->
      {@const powder = grindEffect.grind}
      {@const grains = grindGrains(powder.diameterUm, powder.surfaceAreaM2)}
      <g
        class="ground-powder"
        data-diameter-um={powder.diameterUm.toExponential(3)}
        data-surface-area-m2={powder.surfaceAreaM2.toExponential(3)}
        data-grain-count={grains.count}
        data-grain-radius={grains.radius.toFixed(2)}
        data-rate-coupled={powder.rateCoupled ? "true" : "false"}
        aria-label={t("ground to {diameter} µm, exposing {area} m²", {
          diameter: formatReading(powder.diameterUm, 0),
          area: formatReading(powder.surfaceAreaM2, 4),
        })}
      >
        {#each Array.from({ length: grains.count }, (_, i) => i) as i (i)}
          <circle
            class="powder-grain"
            cx={INNER_X + 4 + ((i * 17) % Math.max(1, INNER_W - 8))}
            cy={BOTTOM_Y - 3 - ((i * 5) % Math.max(2, Math.round(Math.max(4, solidH + 4))))}
            r={grains.radius}
          />
        {/each}
      </g>
    {/if}
    {#if decayEffect?.decay && decayEffect.decay.moles > 0}
      <!-- GUI-099 ANIM-8: decay drawn from the DECAY, not from an
           instrument being held. `ln2 ÷ half-life × moles` is the same
           activity the Geiger reads, so a long-lived tracer ticks slowly
           and a large parcel ticks often. -->
      {@const gone = decayEffect.decay}
      {@const ticking = decayTicks(gone.moles, gone.halfLifeS)}
      {#if ticking.ticks > 0}
        <g
          class="decaying"
          data-decayed-moles={gone.moles.toExponential(3)}
          data-half-life-s={gone.halfLifeS.toExponential(3)}
          data-decay-moles-per-second={ticking.molesPerSecond.toExponential(3)}
          data-tick-count={ticking.ticks}
          data-tick-period-s={ticking.periodS.toFixed(2)}
          aria-label={t("{parent} decaying to {daughter} by {mode}, {moles} mol so far", {
            parent: t(gone.parent),
            daughter: t(gone.daughter),
            mode: t(gone.mode),
            moles: formatReading(gone.moles, 5),
          })}
        >
          {#each Array.from({ length: ticking.ticks }, (_, i) => i) as i (i)}
            <line
              class="decay-tick"
              x1={INNER_X + 6 + ((i * 21) % Math.max(1, INNER_W - 12))}
              y1={BOTTOM_Y - 8 - ((i * 9) % Math.max(4, Math.round(Math.max(8, liquidH) * 0.7)))}
              x2={INNER_X + 9 + ((i * 21) % Math.max(1, INNER_W - 12))}
              y2={BOTTOM_Y - 11 - ((i * 9) % Math.max(4, Math.round(Math.max(8, liquidH) * 0.7)))}
              style={`animation-duration:${ticking.periodS.toFixed(2)}s;animation-delay:${((i * ticking.periodS) / ticking.ticks).toFixed(2)}s`}
            />
          {/each}
        </g>
      {/if}
    {/if}
    {#if persistentEnzymeReadouts.length > 0 && liquidH > 0 && substrateTurbidity > 0.02}
      <!-- GUI-099 ANIM-8: the substrate, visibly there. The conversion had
           a caption percentage beside a liquid that never changed — a
           number nothing on the stage agreed with. Milk clouded with
           undigested substrate clears as the enzyme works, so the haze IS
           `1 − converted_fraction`. -->
      <rect
        class="substrate-haze"
        x={INNER_X + 1}
        y={BOTTOM_Y - liquidH}
        width={INNER_W - 2}
        height={liquidH}
        data-substrate-turbidity={substrateTurbidity.toFixed(4)}
        style={`opacity:${(substrateTurbidity * 0.4).toFixed(3)}`}
      >
        <title>{t("{percent}% of the substrate is still unconverted", {
          percent: Math.round(substrateTurbidity * 100),
        })}</title>
      </rect>
    {/if}
    {#if mixEffect?.mixThermal && mixEffect.mixThermal.temperatureIntoK > 0}
      <!-- GUI-099 ANIM-9: the adiabatic balance the swirl never showed.
           All three temperatures are on one warmth ramp, so their real
           order is what the reader sees: the mixture sits BETWEEN the two
           that made it, which is the whole content of the calculation and
           the thing a learner is asked to predict. A mix whose heat of
           mixing carried it outside that pair is marked rather than
           clamped into looking ordinary. -->
      {@const bands = mixThermalBands(
        mixEffect.mixThermal.temperatureAK,
        mixEffect.mixThermal.temperatureBK,
        mixEffect.mixThermal.temperatureIntoK,
      )}
      {@const bandY = Math.max(2, BOTTOM_Y - Math.max(6, liquidH) - 11)}
      <g
        class="mix-thermal"
        class:outside-pair={!bands.between}
        data-temperature-a-k={mixEffect.mixThermal.temperatureAK.toFixed(2)}
        data-temperature-b-k={mixEffect.mixThermal.temperatureBK.toFixed(2)}
        data-temperature-into-k={mixEffect.mixThermal.temperatureIntoK.toFixed(2)}
        data-mix-spread-k={bands.spreadK.toFixed(2)}
        data-settled-between={bands.between ? "true" : "false"}
        aria-label={t("{a} °C and {b} °C settled at {into} °C", {
          a: formatReading(mixEffect.mixThermal.temperatureAK - 273.15, 0),
          b: formatReading(mixEffect.mixThermal.temperatureBK - 273.15, 0),
          into: formatReading(mixEffect.mixThermal.temperatureIntoK - 273.15, 0),
        })}
      >
        {#each [{ w: bands.a, x: 0 }, { w: bands.b, x: 1 }, { w: bands.into, x: 2 }] as band, i (i)}
          <rect
            class="mix-band"
            class:settled={i === 2}
            x={INNER_X + 3 + i * ((INNER_W - 6) / 3)}
            y={bandY}
            width={(INNER_W - 6) / 3 - 1.5}
            height="8"
            rx="2"
            style={`--warmth:${band.w.toFixed(3)}`}
          />
        {/each}
        <text x={INNER_X + INNER_W / 2} y={bandY + 5.8} text-anchor="middle">
          {formatReading(mixEffect.mixThermal.temperatureIntoK - 273.15, 0)} °C
        </text>
      </g>
    {/if}
    {#if dehydrateEffect?.hydration || rehydrateEffect?.hydration}
      <!-- GUI-099 ANIM-9, EXP-33: the colour change already arrived through
           the scene; the WATER never did, so a hydrate driven off at 380 K
           steamed exactly as much as one that lost a drop. Driving off
           feeds the same plume a boil uses, at the moles the engine says
           left and at the temperature it says they left at; rehydration
           draws the water going back in. -->
      {@const water = (dehydrateEffect ?? rehydrateEffect)!.hydration!}
      {@const wet = water.drivingOff ? dehydrateEffect! : rehydrateEffect!}
      <g
        class="hydration"
        class:driving-off={water.drivingOff}
        data-water-moles={water.waterMoles.toExponential(3)}
        data-formula-units={water.formulaUnits.toExponential(3)}
        data-hydration-at-k={water.atK === undefined ? "" : water.atK.toFixed(1)}
        data-hydration-direction={water.drivingOff ? "out" : "in"}
        aria-label={water.drivingOff
          ? t("{moles} mol of water driven off at {celsius} °C", {
              moles: formatReading(water.waterMoles, 4),
              celsius: formatReading((water.atK ?? 273.15) - 273.15, 0),
            })
          : t("{moles} mol of water taken back into the hydrate", {
              moles: formatReading(water.waterMoles, 4),
            })}
      >
        {#each Array.from({ length: Math.max(2, Math.round(2 + wet.magnitude * 5)) }, (_, i) => i) as i (i)}
          <circle
            class="hydration-drop"
            cx={INNER_X + 6 + ((i * 23) % Math.max(1, INNER_W - 12))}
            cy={BOTTOM_Y - Math.max(6, liquidH) - 2}
            r={0.9 + wet.magnitude * 1.1}
            style={`--water-travel:${Math.max(6, Math.max(8, liquidH) - 6)}px;animation-delay:${(i * 0.21).toFixed(2)}s`}
          />
        {/each}
      </g>
    {/if}
    {#if electrolysisEffect?.electrolysis && liquidH > 0}
      {@const run = electrolysisEffect.electrolysis}
      {@const largest = Math.max(run.anodeGas?.moles ?? 0, run.cathodeGas?.moles ?? 0)}
      {@const playback = (electrolysisEffect.durationMs ?? effectWindowMs("electrolyse")) / 1000}
      {@const strength = effervescenceStrength({
        ...electrolysisEffect, reading: largest, gasProduction: { molesPerSecond: largest / Math.max(run.seconds, 1) },
      }, vessel.liquid?.volume_l ?? 0, vessel.temperature_k, vessel.pressure_pa)}
      {@const count = electrodePairBubbles(strength, run.anodeGas?.moles, run.cathodeGas?.moles)}
      {@const period = Math.min(3.1, Math.max(.65, bubblePeriodS(largest / playback)))}
      {#key electrolysisEffect.at}
      <g
        class="electrolysis-bubbles"
        clip-path={`url(#vclip-${vessel.id})`}
        data-coulombs={run.coulombs.toExponential(3)}
        data-electron-moles={run.electronMoles.toExponential(3)}
        data-anode-bubbles={count.anode}
        data-cathode-bubbles={count.cathode}
        data-anode-moles={run.anodeGas?.moles.toExponential(3)}
        data-cathode-moles={run.cathodeGas?.moles.toExponential(3)}
      >
        {#each [
          { name: "anode", x: electrodes.anodeX, n: count.anode, gas: run.anodeGas },
          { name: "cathode", x: electrodes.cathodeX, n: count.cathode, gas: run.cathodeGas },
        ] as pole (pole.name)}
          {#if pole.gas}
            {@const micro = pole.gas.moles < .001}
            <g data-pole={pole.name}>
              <title>{t(pole.name)} · {typesetFormula(pole.gas.species)} · {formatReading(micro ? pole.gas.moles * 1e6 : pole.gas.moles, micro ? 2 : 4)} {micro ? "µmol" : "mol"}</title>
              {#each Array.from({ length: pole.n }, (_, i) => i) as i (i)}
                {@const y = electrodes.tip - (electrodes.tip - electrodes.wetTop) * .68 * scatter(i, 1)}
                {@const radius = Math.min(liquidH * .2, (.62 + strength * 1.5) * (.72 + .6 * scatter(i, 2)))}
                {@const rise = Math.max(0, y - electrodes.surface)}
                <circle class="electrode-bubble" cx={pole.x + (pole.name === "anode" ? -1 : 1) * (2 + radius)}
                  cy={y} r={radius}
                  style={`--electrode-rise:${rise}px;--electrode-period:${period}s;--electrode-delay:${-period * i / pole.n}s`} />
              {/each}
            </g>
          {/if}
        {/each}
      </g>
      {/key}
    {/if}
    {#if fermentEffect?.fermentation && liquidH > 0}
      <!-- GUI-099 ANIM-3: fermentation is SLOW, and how slow is a computed
           number — `carbon_dioxide_moles ÷ seconds`. One visible bubble is
           about a millilitre of gas, so the tempo is that volume divided by
           the rate: a lively dough bubbles every second, an overnight brew
           every few. -->
      {@const ferment = fermentEffect.fermentation}
      {@const period = bubblePeriodS(ferment.molesPerSecond)}
      {@const fCount = Math.max(2, Math.round(2 + fermentEffect.magnitude * 6))}
      <g
        class="fermenting"
        data-co2-moles={ferment.carbonDioxideMoles.toExponential(3)}
        data-ferment-seconds={ferment.seconds.toFixed(1)}
        data-co2-moles-per-second={ferment.molesPerSecond.toExponential(3)}
        data-bubble-period-s={period.toFixed(2)}
        aria-label={t("fermenting: {moles} mol CO₂ over {seconds} s, a bubble every {period} s", {
          moles: formatReading(ferment.carbonDioxideMoles, 4),
          seconds: formatReading(ferment.seconds, 0),
          period: formatReading(period, 1),
        })}
      >
        {#each Array.from({ length: fCount }, (_, i) => i) as i (i)}
          <circle
            class="ferment-bubble"
            cx={INNER_X + 6 + ((i * 23) % Math.max(1, INNER_W - 12))}
            cy={BOTTOM_Y - 4}
            r={1.1 + fermentEffect.magnitude * 0.9}
            style={`--rise:${Math.max(6, liquidH - 6)}px;animation-duration:${period.toFixed(2)}s;animation-delay:${((i * period) / fCount).toFixed(2)}s`}
          />
        {/each}
      </g>
    {/if}
    {#if uvEffect?.uv}
      <!-- GUI-099 ANIM-3: the beam that goes in, and what is left of it on
           the far side. The exit band's opacity IS `transmitted_fraction`;
           a sunscreen that works leaves almost nothing. -->
      {@const uv = uvEffect.uv}
      {@const beamY = BOTTOM_Y - Math.max(10, liquidH / 2) - 4}
      {@const beamColour = wavelengthColour(uv.wavelengthNm > 0 ? uv.wavelengthNm : null)}
      <g
        class="uv-beam"
        data-transmitted-fraction={uv.transmittedFraction.toFixed(4)}
        data-wavelength-nm={uv.wavelengthNm.toFixed(0)}
        data-uv-band={uv.band}
        aria-label={t("{band} at {wavelength} nm: {percent}% through {material}", {
          band: t(uv.band),
          wavelength: formatReading(uv.wavelengthNm, 0),
          percent: Math.round(uv.transmittedFraction * 100),
          material: t(uv.material),
        })}
      >
        <rect class="uv-in" x="0" y={beamY} width={INNER_X} height="7" style={`fill:${beamColour}`} />
        <rect
          class="uv-out"
          x={INNER_X + INNER_W}
          y={beamY}
          width={Math.max(2, 100 - INNER_X - INNER_W)}
          height="7"
          style={`fill:${beamColour};opacity:${(0.06 + uv.transmittedFraction * 0.94).toFixed(3)}`}
        />
        <text class="uv-readout" x={INNER_X + INNER_W / 2} y={beamY - 3} text-anchor="middle">
          {Math.round(uv.transmittedFraction * 100)}%
        </text>
        <title>{engineText(uv.mechanism)}</title>
      </g>
    {/if}
    {#if active("vent", VENT_WISP_MS) && !sealed && liquidH === 0 && !steaming}
      <!-- Gas leaving the open mouth: wisps above the rim, not in the liquid. -->
      {#each [42, 50, 58] as x, i (x)}
        <path
          class="vent"
          d={`M ${x} 8 q 3 -5 0 -10 q -3 -5 0 -10`}
          style={`animation-delay:${i * 0.4}s`}
        />
      {/each}
    {/if}
    {#if active("drip", effectWindowMs("drip"))}
      <!-- The burette's drop: falls from above the mouth to the surface. -->
      <circle
        class="drip"
        cx="50"
        cy="2"
        r="2"
        style={`--fall-to:${BOTTOM_Y - Math.max(liquidH, 6) - 2}px`}
      />
    {/if}
    {#if active("swirl", effectWindowMs("swirl")) && liquidH > 0}
      {@const sMag = mag("swirl", effectWindowMs("swirl"))}
      {@const sScale = 0.4 + sMag * 0.6}
      {#key stirEffect?.at}
      <ellipse
        class="swirl"
        cx="50"
        cy={BOTTOM_Y - liquidH / 2}
        rx={(INNER_W / 2 - 6) * sScale}
        ry={Math.min(8, liquidH / 3) * sScale}
      />
      <g class="stirrer" aria-hidden="true" style={`transform-origin:50px ${BOTTOM_Y - 6}px`}>
        <rect x="42" y={BOTTOM_Y - 8} width="16" height="4" rx="2" />
      </g>
      {/key}
      {#if stirEffect?.stir}
        {@const playback = Math.min(3.2, (stirEffect.durationMs ?? STIR_READOUT_MS) / 1000)}
        {@const plateY = Math.max(1, BOTTOM_Y - liquidH - 21)}
        {#key stirEffect.at}
        <g
          class="stir-result"
          aria-label={t("stirring resuspended {percent}% at {speed} meters per second", {
            percent: Math.round(stirEffect.stir.resuspendedFraction * 100),
            speed: stirEffect.stir.tipSpeedMS.toFixed(3),
          })}
        >
          {#if suspensionDepth > 0}
            <g clip-path={`url(#vclip-${vessel.id})`} aria-hidden="true">
              {#each stirEffect.stir.solids.slice(0, 3) as solid, solidIndex (solid.species)}
                {@const count = Math.ceil(solid.liftedFraction * 16)}
                {#each Array.from({ length: count }, (_, i) => i + solidIndex * 16) as index (index)}
                  {@const r = Math.min(suspensionDepth * .12, (.7 + Math.min(1.3, solid.moles * 12)) * (.68 + .65 * scatter(index, 2)))}
                  {@const y = suspensionFloor - r - suspensionDepth * .07 * scatter(index, 1)}
                  {@const rise = (y - suspensionTop - r) * (.25 + .68 * scatter(index, 3)) * (.45 + .55 * solid.liftedFraction)}
                  {@const turn = (scatter(index, 4) - .5) * INNER_W * .35}
                  <circle
                    class="resuspended-particle"
                    cx={50 + (scatter(index) - .5) * INNER_W * .56}
                    cy={y}
                    {r}
                    fill={solid.colour}
                    style={`--resuspend-rise:${rise}px;--resuspend-turn:${turn}px;--resuspend-delay:${playback * .22 * scatter(index, 5)}s;--resuspend-duration:${playback * .76}s`}
                  />
                {/each}
              {/each}
            </g>
          {/if}
          <!-- Above the surface: the hollow the bar draws is below it. -->
          <rect x="18" y={plateY} width="64" height="13" rx="3" />
          <text x="50" y={plateY + 6} text-anchor="middle">↻ {Math.round(stirEffect.stir.resuspendedFraction * 100)}% · {stirEffect.stir.tipSpeedMS.toFixed(3)} m/s</text>
          <text class="rate-boundary" x="50" y={plateY + 11} text-anchor="middle">
            {t(stirEffect.stir.rateCoupled ? "reaction rates coupled" : "mixing only — rates unchanged")}
          </text>
        </g>
        {/key}
      {/if}
    {/if}
    {#if active("burst", effectWindowMs("burst"))}
      <!-- GUI-128. The seal failing used to look the same however hard it
           failed: eight identical shards at eight fixed angles and one
           ring. Only the distance and the radius moved with the
           magnitude, so a hairline vent and a flask coming apart drew the
           same picture at two sizes.

           Now the COUNT is the magnitude — six shards at the threshold,
           twenty when the headspace was far over the rating — and every
           shard has its own angle, length, size and spin, scattered from
           its index so the star is a burst rather than a snowflake. Two
           rings, staggered, because a pressure wave is not one edge; and
           a flash, which is the part a reader actually catches out of the
           corner of an eye. -->
      {@const burstMag = mag("burst", effectWindowMs("burst"))}
      {@const shards = Math.round(6 + burstMag * 14)}
      <g class="burst" aria-hidden="true" style={`--burst-distance:${18 + burstMag * 30}px`}>
        <circle class="flash" cx="50" cy="65" r={10 + burstMag * 10} />
        {#each Array.from({ length: shards }, (_, i) => i) as i (i)}
          {@const angle = (i * 360) / shards + (scatter(i) - 0.5) * (300 / shards)}
          {@const size = 0.65 + scatter(i, 1) * 0.8}
          <path
            d={`M 47 65 l ${(6 * size).toFixed(2)} ${(-4 * size).toFixed(2)} l ${(-1 * size).toFixed(2)} ${(7 * size).toFixed(2)} z`}
            style={`--angle:${angle.toFixed(1)}deg;--reach:${(0.55 + scatter(i, 2) * 0.75).toFixed(2)};--spin:${(140 + scatter(i, 3) * 260).toFixed(0)}deg;--shard-delay:${(scatter(i, 4) * 0.18).toFixed(3)}s`}
          />
        {/each}
        <circle cx="50" cy="65" r={18 + burstMag * 14} />
        <circle class="second" cx="50" cy="65" r={11 + burstMag * 9} />
      </g>
    {/if}
    {#if plateEffect}
      <!-- GUI-099 ANIM-8: the coating's thickness is the moles that came
           out. The shimmer's magnitude was a hard-coded 1, so a copper
           blush on a nail and a nail gone orange drew the same rectangle. -->
      {@const coat = plateEffect.plating}
      {@const thickness = 2 + plateEffect.magnitude * 8}
      <g
        class="plating"
        data-plated-moles={(coat?.moles ?? plateEffect.reading ?? 0).toExponential(3)}
        data-plating-thickness={plateEffect.magnitude.toFixed(3)}
        data-plated-onto={coat?.onto ?? ""}
        aria-label={t("{moles} mol of {species} plated onto {onto}", {
          moles: formatReading(coat?.moles ?? plateEffect.reading ?? 0, 4),
          species: t(coat?.species ?? plateEffect.species ?? "metal"),
          onto: t(coat?.onto ?? "metal"),
        })}
      >
        <rect
          class="shimmer"
          x={INNER_X}
          y={BOTTOM_Y - Math.max(solidH, thickness)}
          width={INNER_W}
          height={Math.max(solidH, thickness)}
          style={`opacity:${(0.2 + plateEffect.magnitude * 0.6).toFixed(3)}`}
        />
      </g>
    {/if}

    <!-- GUI-062: instruments drawn on the bench while their operation is live. -->
    {#if titrationPlayback}
      {@const colH = 56}
      {@const fillH = colH * (1 - buretteFraction)}
      {@const colTop = 4}
      <g class="instrument burette-inst" aria-label={t("burette")}>
        <line class="stand" x1="97" y1="0" x2="97" y2="130" />
        <line class="stand-base" x1="91" y1="130" x2="100" y2="130" />
        <line class="clamp" x1="92" y1="10" x2="97" y2="10" />
        <rect class="burette-col" x="90" y={colTop} width="5" height={colH} rx="1" />
        <rect class="burette-fill" x="91" y={colTop + (colH - fillH)} width="3" height={fillH} rx="0.5" />
        <path class="burette-tap" d="M 90 60 L 95 60 L 94 63 L 92.5 66 L 91 63 Z" />
        <rect class="burette-tip" x="91.5" y="66" width="2" height="4" />
        <line class="burette-tube" x1="92.5" y1="70" x2="50" y2="6" />
        {#if !reducedMotion}
          <circle class="burette-drop" cx="50" cy="6" r="1.4" />
        {/if}
      </g>
    {/if}
    {#if thermometerEffect}
      {@const tipY = BOTTOM_Y - Math.max(liquidH * 0.5, 10)}
      {@const reading = formatReading(thermometerEffect.reading ?? tempC, 1)}
      <g class="instrument thermometer-inst" aria-label={t("temperature probe: {value} °C", { value: reading })}>
        <rect class="meter-body thermometer-meter" x="14" y="2" width="25" height="19" rx="4" />
        <rect class="meter-screen" x="17" y="6" width="19" height="8" rx="1.5" />
        <text class="meter-value" x="26.5" y="12" text-anchor="middle">{reading}</text>
        <text class="meter-unit" x="26.5" y="18" text-anchor="middle">°C</text>
        <rect class="therm-stem" x="32" y="4" width="2" height={tipY - 4} rx="0.8" />
        <ellipse class="therm-bulb" cx="33" cy={tipY} rx="2.8" ry="3.2" />
        <rect class="therm-mercury" x="32.3" y={Math.max(tipY - 18, 10)} width="1.4" height={Math.min(18, tipY - 10)} rx="0.5" />
      </g>
    {/if}
    {#if phProbeEffect}
      {@const tipY = BOTTOM_Y - Math.max(liquidH * 0.5, 10)}
      {@const measuredPh = phProbeEffect.reading ?? phReading}
      {@const reading = measuredPh === undefined ? "—" : formatReading(measuredPh, 2)}
      <g class="instrument ph-inst" aria-label={t("pH probe: {value}", { value: reading })}>
        <rect class="meter-body ph-meter" x="68" y="2" width="28" height="19" rx="4" />
        <rect class="meter-screen" x="71" y="6" width="22" height="8" rx="1.5" />
        <text class="meter-value" x="82" y="12" text-anchor="middle">{reading}</text>
        <text class="meter-unit" x="82" y="18" text-anchor="middle">pH</text>
        <rect class="probe-stem" x="64" y="4" width="2" height={tipY - 4} rx="0.8" />
        <ellipse class="probe-tip" cx="65" cy={tipY} rx="2.2" ry="3.6" />
        <path class="probe-wire" d="M65 4 C65 -1 72 -1 75 3" />
      </g>
    {/if}
    {#if balanceEffect}
      {@const reading = formatReading(balanceEffect.reading ?? vessel.mass_g, 2)}
      <g class="instrument balance-inst" aria-label={t("balance reading: {value} g", { value: reading })}>
        <rect class="balance-pan" x="19" y="120" width="62" height="5" rx="2.5" />
        <path class="balance-neck" d="M28 125 H72 L78 132 H22 Z" />
        <rect class="balance-body" x="16" y="131" width="68" height="8" rx="3" />
        <rect class="balance-screen" x="57" y="132.5" width="20" height="5" rx="1" />
        <text class="balance-value" x="67" y="136.4" text-anchor="middle">{reading} g</text>
        <circle class="balance-key" cx="22" cy="135" r="1.5" />
        <circle class="balance-key" cx="27" cy="135" r="1.5" />
      </g>
    {/if}
    {#if pressureEffect}
      {@const pressure = pressureEffect.reading ?? vessel.pressure_pa / 1000}
      {@const reading = formatReading(pressure, 1)}
      {@const needleAngle = -120 + Math.min(1, Math.max(0, pressure / 500)) * 240}
      <g class="instrument pressure-inst" aria-label={t("pressure gauge reading: {value} kPa", { value: reading })}>
        <path class="gauge-hose" d="M68 31 C61 35 60 42 57 49" />
        <circle class="gauge-case" cx="79" cy="20" r="15" />
        <path class="gauge-safe" d="M68.5 27.5 A13 13 0 1 1 89.5 27.5" />
        <path class="gauge-warning" d="M89.5 27.5 A13 13 0 0 0 92 19" />
        {#each [-120, -80, -40, 0, 40, 80, 120] as angle (angle)}
          <line class="gauge-tick" x1="79" y1="7.5" x2="79" y2="10" transform={`rotate(${angle} 79 20)`} />
        {/each}
        <line class="gauge-needle" x1="79" y1="20" x2="79" y2="10" transform={`rotate(${needleAngle} 79 20)`} />
        <circle class="gauge-pin" cx="79" cy="20" r="2" />
        <rect class="gauge-readout" x="68" y="24" width="22" height="6" rx="1.5" />
        <text class="gauge-value" x="79" y="28.4" text-anchor="middle">{reading}</text>
        <text class="gauge-unit" x="79" y="34" text-anchor="middle">kPa</text>
      </g>
    {/if}
    {#if volumeEffect}
      {@const volume = Math.max(0, volumeEffect.reading ?? 0)}
      {@const reading = formatReading(volume, volume < 100 ? 1 : 0)}
      {@const fraction = Math.min(1, volume / 1000)}
      {@const pistonX = 60 - fraction * 36}
      {@const handleX = pistonX - 18}
      <g class="instrument volume-inst" aria-label={t("gas volume meter reading: {value} mL", { value: reading })}>
        <path class="syringe-hose" d="M67 24 H75 C85 24 83 7 73 7 H58 Q50 7 50 14" />
        <rect class="syringe-barrel" x="20" y="14" width="47" height="20" rx="3" />
        <rect class="syringe-gas" x={pistonX} y="16" width={65 - pistonX} height="16" rx="1" />
        <line class="syringe-flange" x1="20" y1="11" x2="20" y2="37" />
        <line class="syringe-piston" x1={pistonX} y1="16" x2={pistonX} y2="32" />
        <line class="syringe-rod" x1={handleX} y1="24" x2={pistonX} y2="24" />
        <line class="syringe-handle" x1={handleX} y1="17" x2={handleX} y2="31" />
        {#each [26, 32, 38, 44, 50, 56, 62] as x, index (x)}
          <line class="syringe-tick" x1={x} y1="14" x2={x} y2={index % 2 === 0 ? 20 : 18} />
        {/each}
        <rect class="syringe-screen" x="24" y="38" width="39" height="10" rx="2" />
        <text class="syringe-value" x="43.5" y="45" text-anchor="middle">{reading} mL</text>
      </g>
    {/if}
    {#if conductivityEffect}
      {@const conductivity = Math.max(0, conductivityEffect.reading ?? 0)}
      {@const reading = formatReading(conductivity, conductivity < 100 ? 1 : 0)}
      {@const signal = Math.min(1, Math.log10(conductivity + 1) / 6)}
      {@const tipY = BOTTOM_Y - Math.max(liquidH * 0.5, 10)}
      <g class="instrument conductivity-inst" style={`--conductivity:${signal};--conductivity-opacity:${0.25 + signal * 0.65}`} aria-label={t("modeled conductivity estimate: {value} µS/cm", { value: reading })}>
        <rect class="conductivity-meter" x="68" y="2" width="29" height="21" rx="4" />
        <rect class="conductivity-screen" x="71" y="6" width="23" height="8" rx="1.5" />
        <text class="conductivity-value" x="82.5" y="12" text-anchor="middle">≈{reading}</text>
        <text class="conductivity-unit" x="82.5" y="18" text-anchor="middle">µS/cm</text>
        <path class="conductivity-wire" d="M73 22 C68 28 65 27 64 33" />
        <rect class="conductivity-probe" x="61" y="31" width="6" height={Math.max(8, tipY - 31)} rx="2.5" />
        <line class="conductivity-electrode" x1="62.5" y1={tipY - 5} x2="62.5" y2={tipY} />
        <line class="conductivity-electrode" x1="65.5" y1={tipY - 5} x2="65.5" y2={tipY} />
      </g>
    {/if}
    {#if calorimeterEffect}
      {@const energy = calorimeterEffect.reading ?? 0}
      {@const reading = formatReading(energy, 2)}
      <g class="instrument calorimeter-inst" aria-label={t("calorimeter reading: {value} kJ relative to 25 °C", { value: reading })}>
        <path class="calorimeter-jacket" d={`M${Math.max(10, INNER_X - 5)} 66 L${Math.max(10, INNER_X - 5)} 128 Q50 138 ${Math.min(90, INNER_X + INNER_W + 5)} 128 L${Math.min(90, INNER_X + INNER_W + 5)} 66`} />
        <path class="calorimeter-lid" d={`M${Math.max(9, INNER_X - 6)} 66 H${Math.min(91, INNER_X + INNER_W + 6)}`} />
        <rect class="calorimeter-screen" x="34" y="121" width="32" height="9" rx="2" />
        <text class="calorimeter-value" x="50" y="127" text-anchor="middle">{energy >= 0 ? "+" : ""}{reading} kJ</text>
      </g>
    {/if}
    {#if uvvisEffect}
      {@const absorbance = Math.max(0, uvvisEffect.reading ?? 0)}
      {@const reading = formatReading(absorbance, 3)}
      {@const wavelength = wavelengthFromUnit(uvvisEffect.unit)}
      {@const wavelengthText = wavelength === null ? "—" : formatReading(wavelength, 0)}
      {@const beam = wavelengthColour(wavelength)}
      {@const transmittance = Math.pow(10, -absorbance)}
      <g class="instrument uvvis-inst" style={`--beam:${beam};--transmittance:${0.12 + transmittance * 0.88}`} aria-label={t("UV-Vis peak absorbance: {value} AU at {wavelength} nm", { value: reading, wavelength: wavelengthText })}>
        <rect class="uvvis-body" x="2" y="43" width="39" height="42" rx="7" />
        <path class="uvvis-lid" d="M5 54 Q21.5 43 38 54" />
        <rect class="uvvis-cuvette" x="18" y="50" width="8" height="18" rx="1" />
        <line class="uvvis-beam input" x1="6" y1="59" x2="18" y2="59" />
        <line class="uvvis-beam output" x1="26" y1="59" x2="37" y2="59" />
        <rect class="uvvis-screen" x="8" y="71" width="27" height="9" rx="2" />
        <text class="uvvis-value" x="21.5" y="76" text-anchor="middle">A {reading}</text>
        <text class="uvvis-wavelength" x="21.5" y="83" text-anchor="middle">{wavelengthText} nm</text>
      </g>
    {/if}
    {#if chromatographEffect && chromatographEffect.bands?.length}
      {@const maxRetention = Math.max(chromatographEffect.voidTimeS ?? 0, ...chromatographEffect.bands.map((band) => band.retentionTimeS), 1)}
      {@const count = chromatographEffect.bands.length}
      <g class="instrument chromatograph-inst" aria-label={t("chromatography column: {count} computed retention bands", { count })}>
        <path class="chromatograph-tube" d="M18 29 C28 29 28 38 34 43" />
        <rect class="chromatograph-body" x="2" y="9" width="18" height="84" rx="7" />
        <rect class="chromatograph-column" x="7" y="18" width="8" height="58" rx="4" />
        <rect class="chromatograph-solvent" x="8" y="12" width="6" height="8" rx="2" />
        <path class="chromatograph-flow" d="M11 21 V72" />
        {#each chromatographEffect.bands as band, i (`${band.species}-${band.retentionTimeS}`)}
          {@const position = 23 + (band.retentionTimeS / maxRetention) * 47}
          {@const thickness = Math.max(1.6, Math.min(5.5, 1.6 + (band.widthS / maxRetention) * 24))}
          <rect
            class="chromatograph-band band-{i % 5}"
            x="7.6"
            y={position}
            width="6.8"
            height={thickness}
            rx={Math.min(2, thickness / 2)}
            style={`--band-travel:${position - 22}px;--band-delay:${i * 0.16}s;--band-opacity:${0.38 + Math.min(1, band.relativeArea) * 0.62}`}
          >
            <title>{t("{species}: retention {time} s, relative area {area}%", { species: t(band.species), time: formatReading(band.retentionTimeS, 1), area: formatReading(band.relativeArea * 100, 0) })}</title>
          </rect>
        {/each}
        <rect class="chromatograph-screen" x="1" y="80" width="20" height="13" rx="2.5" />
        <text class="chromatograph-count" x="11" y="86" text-anchor="middle">{count} {t(count === 1 ? "band" : "bands")}</text>
        <text class="chromatograph-plates" x="11" y="91" text-anchor="middle">N {chromatographEffect.plates ?? "—"}</text>
      </g>
    {/if}
    {#if inspectionEffect?.appearance}
      {@const appearance = inspectionEffect.appearance}
      {@const cloudCount = Math.round(2 + Math.min(1, appearance.cloudiness) * 14)}
      {@const cloudiness = formatReading(Math.min(1, appearance.cloudiness) * 100, 0)}
      <g class="inspection-inst" aria-label={`${t("magnified computed appearance")}. ${t("computed turbidity {value}%", { value: cloudiness })}`}>
        <g>
          <circle class="inspection-field" cx="77" cy="39" r="18" />
          {#if appearance.liquidRgb}
            <path class="inspection-liquid" d="M60.42 32 Q77 29 93.58 32 A18 18 0 1 1 60.42 32 Z" fill={rgb(appearance.liquidRgb)} />
            <path class="inspection-meniscus" d="M61 32 Q77 29 93 32" />
          {/if}
          {#each Array.from({ length: cloudCount }, (_, i) => i) as i (i)}
            <circle
              class="inspection-speck"
              cx={77 + Math.cos(i * 2.4) * Math.sqrt(i / cloudCount) * 15}
              cy={39 + Math.sin(i * 2.4) * Math.sqrt(i / cloudCount) * 15}
              r={0.7 + (i % 3) * 0.32}
              opacity={0.18 + Math.min(1, appearance.cloudiness) * 0.68}
            />
          {/each}
          {#if appearance.deposit}
            <path class="inspection-deposit" fill={rgb(appearance.deposit.rgb)} d="M66.8 53 Q71 50 77 52 Q83 49 87.2 53 Q77 60 66.8 53 Z">
              <title>{typesetFormula(t(appearance.deposit.species))}</title>
            </path>
          {/if}
          {#if appearance.bubbling}
            {#each [68, 74, 80, 86] as x, i (x)}
              <circle class="inspection-bubble" cx={x} cy={49 - (i % 2) * 5} r={1.4 + (i % 2) * 0.7} style={`animation-delay:${i * 0.22}s`} />
            {/each}
          {/if}
        </g>
        <circle class="magnifier-rim" cx="77" cy="39" r="19.5" />
        <path class="magnifier-handle" d="M90.5 53 L101 66" />
      </g>
    {/if}
    {#if geigerEffect}
      {@const activity = Math.max(0, geigerEffect.reading ?? 0)}
      {@const reading = formatReading(activity, activity < 10 ? 1 : 0)}
      {@const cadence = Math.max(0.13, 0.95 - geigerEffect.magnitude * 0.82)}
      <g class="instrument geiger-inst" style={`--count-cadence:${cadence}s`} aria-label={t("Geiger counter reading: {value} Bq", { value: reading })}>
        <path class="geiger-wire" d="M27 29 C37 34 39 43 43 50" />
        <rect class="geiger-body" x="3" y="5" width="27" height="31" rx="5" />
        <rect class="geiger-screen" x="7" y="10" width="19" height="10" rx="2" />
        <text class="geiger-value" x="16.5" y="16.5" text-anchor="middle">{reading}</text>
        <text class="geiger-unit" x="16.5" y="24.5" text-anchor="middle">Bq</text>
        <circle class="geiger-led" cx="8" cy="29" r="2" />
        <rect class="geiger-probe" x="40" y="44" width="8" height="34" rx="4" transform="rotate(-18 44 61)" />
        {#each [0, 1, 2] as pulse (pulse)}
          <circle class="geiger-pulse" cx="45" cy="76" r={4 + pulse * 3} style={`animation-delay:${pulse * 0.11}s`} />
        {/each}
      </g>
    {/if}

    {#if effervescence > 0 && liquidH > 0 && !boiling && !steaming && !electrolysisEffect}
      {#key gasRelease}
        <Effervescence
          id={vessel.id}
          glass={geom}
          liquidHeight={liquidH}
          strength={effervescence}
          rate={picturedGas?.gasProduction?.molesPerSecond}
          running={gasRelease !== undefined}
          surfaceDisturbed={foamH === 0 && !sealed}
        />
      {/key}
    {/if}

    {#if vessel.label === "cylinder"}
      {#each graduationTicks(geom) as tick (tick.ml)}
        <line class="tick" x1="39" x2="46" y1={tick.y} y2={tick.y} />
        <text class="tick-label" x="37" y={tick.y + 1.5} text-anchor="end">{tick.ml}</text>
      {/each}
    {/if}

    <!-- Grounding shadow: the vessel stands on the bench, not in space. -->
    <ellipse class="shadow" cx="50" cy="131" rx={INNER_W / 2 + 6} ry="3.5" />

    <!-- The glass, drawn over the contents, with a sheen that makes it
         read as glass rather than wireframe. -->
    <path class="glass" d={geom.glass} />
    <path class="glass-shine" d={geom.glass} />
    {#if vessel.boundary === "open"}
      <ellipse class="glass-rim" cx={rim.cx} cy={rim.y} rx={rim.rx} ry={rim.ry} />
    {/if}
    <path class="sheen" d={sheenPaths.left} />
    <path class="sheen faint" d={sheenPaths.right} />
    {#if vessel.boundary !== "open" && headspace.volumeL > 0}
      <!-- GUI-099 ANIM-2: the gas above the liquid, drawn where it actually
           is. Held above atmospheric it reads denser; at one atmosphere it
           is invisible, which is what a headspace at rest should look like. -->
      {@const bandTop = vessel.boundary === "pressure_controlled" ? pistonY + 4 : 14}
      {@const bandHeight = Math.max(0, liquidTopY - bandTop)}
      {#if bandHeight > 1}
        <rect
          class="headspace"
          x={INNER_X + 1}
          y={bandTop}
          width={INNER_W - 2}
          height={bandHeight}
          data-headspace-l={headspace.volumeL.toExponential(3)}
          data-headspace-moles={headspace.moles.toExponential(3)}
          data-headspace-pressure-pa={Math.round(headspace.pressurePa)}
          data-headspace-source={headspace.source}
          data-headspace-gases={vessel.headspace_colour?.gases.join(" ")}
          style={vessel.headspace_colour?.srgb
            ? `fill:${rgb(vessel.headspace_colour.srgb)};opacity:0.850`
            : `opacity:${(0.08 + headspaceTint).toFixed(3)}`}
        >
          <title>{t("{litres} L of headspace gas at {pressure} kPa", {
            litres: formatReading(headspace.volumeL, 3),
            pressure: formatReading(headspace.pressurePa / 1000, 1),
          })}</title>
        </rect>
      {/if}
    {/if}
    {#if flameStarvedEffect?.flameStarved}
      <!-- GUI-099 ANIM-7, KID-12: the flame quit because of the AIR. A
           candle under a jar stops while roughly four fifths of the jar's
           oxygen is still in it, so the readout is that fraction — the
           number that contradicts "it used up all the oxygen" — and the
           flame's remaining opacity is how far the air fell below its own
           share. `burned: 0` means it never caught, and then NO flame is
           drawn: the air was already too thin to light in. -->
      {@const starve = flameStarvedEffect.flameStarved}
      {@const gutter = flameGutter(starve.oxygenFraction, starve.burnedMoles)}
      <g
        class="flame-starved"
        data-oxygen-fraction={starve.oxygenFraction.toFixed(4)}
        data-burned-moles={starve.burnedMoles.toExponential(3)}
        data-guttering={gutter.guttering.toFixed(3)}
        data-caught={gutter.caught ? "true" : "false"}
        aria-label={t("the flame quit at {percent}% oxygen after burning {moles} mol", {
          percent: formatReading(starve.oxygenFraction * 100, 1),
          moles: formatReading(starve.burnedMoles, 4),
        })}
      >
        {#if gutter.caught}
          <path
            class="guttering-flame"
            d={`M 50 14 q ${3 + gutter.guttering * 2} -5 0 -10 q ${-3 - gutter.guttering * 2} -5 0 -9`}
            style={`opacity:${(1 - gutter.guttering * 0.85).toFixed(3)}`}
          />
        {/if}
        <rect class="starve-readout" x={INNER_X + 2} y="2" width={INNER_W - 4} height="9" rx="3" />
        <text x={INNER_X + INNER_W / 2} y="8.4" text-anchor="middle">
          O₂ {formatReading(starve.oxygenFraction * 100, 1)}%
        </text>
      </g>
    {/if}
    {#if autoignitionEffect?.autoignitionGap}
      <!-- GUI-099 ANIM-7, BRD-041: warm, in air, and below the temperature
           it would light itself at — so nothing burns, and the gap IS the
           answer. The bar fills toward the autoignition point and never
           reaches it, because reaching it is a different event. -->
      {@const gap = autoignitionEffect.autoignitionGap}
      {@const approach = autoignitionApproach(gap.temperatureK, gap.autoignitionK)}
      <g
        class="autoignition-gap"
        data-autoignition-k={gap.autoignitionK.toFixed(1)}
        data-temperature-k={gap.temperatureK.toFixed(1)}
        data-gap-k={gap.gapK.toFixed(1)}
        data-approach={approach.approach.toFixed(3)}
        aria-label={t("{gap} K below the temperature {fuel} lights itself at", {
          gap: formatReading(gap.gapK, 0),
          fuel: t(gap.fuel),
        })}
      >
        <rect class="gap-track" x={INNER_X + 3} y="4" width={INNER_W - 6} height="4" rx="2" />
        <rect
          class="gap-fill"
          x={INNER_X + 3}
          y="4"
          width={Math.max(0.5, (INNER_W - 6) * approach.approach)}
          height="4"
          rx="2"
        />
        <text x={INNER_X + INNER_W / 2} y="14" text-anchor="middle">−{formatReading(gap.gapK, 0)} K</text>
      </g>
    {/if}
    {#if didNotIgniteEffect?.didNotIgnite}
      <!-- GUI-099 ANIM-7: the row the audit left open, and the reason it
           was open. `did_not_ignite` carried a vessel id and nothing
           else, so there was no quantity for a visual to be a function
           of and drawing anything would have been a picture of the word.
           The engine now names the absence and the candidate fuel, and
           only ONE of the four is drawable: a fuel that is merely too
           cool gives off vapour, and the wisp is a function of how much
           of it there is, thinned by how far short of catching it
           stands. `no_fuel` draws nothing at all — a beaker of water has
           no fuel to scale anything by — and neither does a smothered or
           an unmodelled one. The reason rides on `data-reason` either
           way, so the absence is still readable from the DOM when there
           is deliberately no shape. -->
      {@const absence = didNotIgniteEffect.didNotIgnite}
      {@const smoke = unlitSmoke(absence.fuelMoles, absence.gapK, absence.reason)}
      <g
        class="did-not-ignite"
        data-reason={absence.reason}
        data-fuel-moles={absence.fuelMoles.toExponential(3)}
        data-gap-k={absence.gapK.toFixed(1)}
        data-oxygen-fraction={absence.oxygenFraction.toFixed(4)}
        data-wisp={smoke.wisp.toFixed(3)}
        data-drawn={smoke.draw ? "true" : "false"}
        aria-label={smoke.draw
          ? t("{fuel} did not catch: {gap} K short of the temperature it burns at", {
              fuel: t(absence.fuel),
              gap: formatReading(absence.gapK, 0),
            })
          : t("nothing ignited")}
      >
        {#if smoke.draw}
          <path
            class="unlit-wisp"
            d={`M 50 16 q ${2 + smoke.wisp * 3} -4 0 -8 q ${-2 - smoke.wisp * 3} -4 0 -8`}
            style={`opacity:${(0.12 + smoke.wisp * 0.43).toFixed(3)}; stroke-width:${(0.8 + smoke.wisp * 1.4).toFixed(2)}`}
          />
        {/if}
      </g>
    {/if}
    {#if spikeEffect?.nuclideSpike}
      <!-- GUI-099 ANIM-7: the tracer's opening activity — the number the
           Geiger will read — on a log ramp, because a becquerel is one
           disintegration a second and a teaching source is megabecquerels. -->
      {@const spike = spikeEffect.nuclideSpike}
      {@const ticks = Math.max(1, Math.round(1 + activityIntensity(spike.activityBq) * 7))}
      <g
        class="nuclide-spike"
        data-activity-bq={spike.activityBq.toExponential(3)}
        data-nuclide-moles={spike.moles.toExponential(3)}
        data-activity-intensity={activityIntensity(spike.activityBq).toFixed(3)}
        data-tick-count={ticks}
        aria-label={t("{nuclide} spiked at {activity} Bq", {
          nuclide: t(spike.nuclide),
          activity: formatReading(spike.activityBq, 0),
        })}
      >
        {#each Array.from({ length: ticks }, (_, i) => i) as i (i)}
          <line
            class="decay-tick"
            x1={INNER_X + 5 + ((i * 19) % Math.max(1, INNER_W - 10))}
            y1={BOTTOM_Y - 6 - ((i * 11) % Math.max(4, Math.round(Math.max(6, liquidH) * 0.7)))}
            x2={INNER_X + 8 + ((i * 19) % Math.max(1, INNER_W - 10))}
            y2={BOTTOM_Y - 9 - ((i * 11) % Math.max(4, Math.round(Math.max(6, liquidH) * 0.7)))}
            style={`animation-delay:${(i * 0.19).toFixed(2)}s`}
          />
        {/each}
      </g>
    {/if}
    {#if thermalEquilibriumEffect?.thermalEquilibrium}
      <!-- GUI-099 ANIM-7: the settled temperature. When the burn consumed
           everything the number is the EXHAUST's and not the glass's, and
           the badge says so and steps off the vessel — "thermal
           equilibrium at 2496 °C" once reached a reader over an empty
           beaker, which is a true number attached to a wrong picture. -->
      {@const settled = thermalEquilibriumEffect.thermalEquilibrium}
      {@const badgeY = settled.holdsNothing ? 2 : Math.max(2, BOTTOM_Y - Math.max(6, liquidH) - 12)}
      <g
        class="thermal-equilibrium"
        class:detached={settled.holdsNothing}
        data-settled-k={settled.temperatureK.toFixed(1)}
        data-reaction-energy-j={settled.reactionEnergyJ === undefined ? "" : settled.reactionEnergyJ.toExponential(3)}
        data-holds-nothing={settled.holdsNothing ? "true" : "false"}
        aria-label={settled.holdsNothing
          ? t("settled at {celsius} °C — the exhaust's temperature; the vessel holds nothing", {
              celsius: formatReading(settled.temperatureK - 273.15, 0),
            })
          : t("settled at {celsius} °C", { celsius: formatReading(settled.temperatureK - 273.15, 0) })}
      >
        <rect x={INNER_X + 2} y={badgeY} width={INNER_W - 4} height={settled.holdsNothing ? 13 : 9} rx="3" />
        <text x={INNER_X + INNER_W / 2} y={badgeY + 6.2} text-anchor="middle">
          ⇌ {formatReading(settled.temperatureK - 273.15, 0)} °C
        </text>
        {#if settled.holdsNothing}
          <text class="equilibrium-boundary" x={INNER_X + INNER_W / 2} y={badgeY + 11.2} text-anchor="middle">
            {t("exhaust, not the glass")}
          </text>
        {/if}
      </g>
    {/if}
    {#if adsorbEffect?.adsorption}
      <!-- GUI-099 ANIM-6, BRD-032: the sorbent, and what the beaker still
           holds. The darkening is `held ÷ (held + still_dissolved)` — the
           share that actually left the water, which is the answer to "can
           charcoal take a dye out of this" — and the loading travels
           beside it as the isotherm's own number. No ceiling is claimed:
           the wire does not carry the capacity, so nothing here draws a
           fraction of a limit nobody stated. -->
      {@const sorb = adsorbEffect.adsorption}
      {@const load = adsorptionDarkening(sorb.heldMoles, sorb.stillDissolvedMoles)}
      {@const bedY = BOTTOM_Y - Math.max(3, solidH) - 2}
      <g
        class="adsorbing"
        data-held-moles={sorb.heldMoles.toExponential(3)}
        data-still-dissolved-moles={sorb.stillDissolvedMoles.toExponential(3)}
        data-removed-fraction={load.removedFraction.toFixed(4)}
        data-loading-mg-per-g={sorb.loadingMgPerG.toExponential(3)}
        aria-label={t("{percent}% of the {sorbate} is on the {sorbent}; {remaining} mol still in solution", {
          percent: Math.round(load.removedFraction * 100),
          sorbate: t(sorb.sorbate),
          sorbent: t(sorb.sorbent),
          remaining: formatReading(sorb.stillDissolvedMoles, 4),
        })}
      >
        <rect
          class="sorbent-bed"
          x={INNER_X + 2}
          y={bedY}
          width={INNER_W - 4}
          height="5"
          rx="1"
          style={`opacity:${load.darkening.toFixed(3)}`}
        />
        <rect class="adsorb-readout" x={INNER_X + 2} y={Math.max(2, bedY - 15)} width={INNER_W - 4} height="13" rx="3" />
        <text x={INNER_X + INNER_W / 2} y={Math.max(2, bedY - 15) + 5.6} text-anchor="middle">
          {Math.round(load.removedFraction * 100)}% · {formatReading(sorb.loadingMgPerG, 1)} mg/g
        </text>
        <text class="adsorb-remainder" x={INNER_X + INNER_W / 2} y={Math.max(2, bedY - 15) + 10.6} text-anchor="middle">
          {formatReading(sorb.stillDissolvedMoles, 4)} mol {t("still in solution")}
        </text>
        {#if sorb.boundary}<title>{engineText(sorb.boundary)}</title>{/if}
      </g>
    {/if}
    {#if thickenEffect?.thickening && thickenEffect.magnitude > 0 && liquidH > 0}
      <!-- GUI-099 ANIM-6: nothing reacts and no mole moves — this is how
           the mixture RESPONDS to being pushed, so the only honest visual
           is resistance to the thing pushing it. Oobleck stirred slowly
           is a liquid and draws none of this; the engine's `sheared_hard`
           is the gate and `strength` is the amount. -->
      {@const shear = thickenEffect.thickening}
      {@const stiff = thickenEffect.magnitude}
      <g
        class="thickening"
        data-shear-strength={shear.strength.toFixed(4)}
        data-solid-mass-fraction={shear.solidMassFraction.toFixed(4)}
        data-tip-speed-m-s={shear.tipSpeedMS.toFixed(4)}
        data-sheared-hard={shear.shearedHard ? "true" : "false"}
        aria-label={t("shear-thickened to {percent}% at {speed} m/s", {
          percent: Math.round(shear.strength * 100),
          speed: formatReading(shear.tipSpeedMS, 3),
        })}
      >
        <!-- The stirrer's path, blunted: the harder the mixture pushes
             back, the shorter the arc it manages to sweep. -->
        <path
          class="shear-arc"
          d={`M ${INNER_X + INNER_W / 2 - (INNER_W / 2 - 6) * (1 - stiff * 0.75)} ${BOTTOM_Y - Math.max(4, liquidH / 2)} a ${(INNER_W / 2 - 6)} ${Math.max(2, liquidH / 4)} 0 0 1 ${2 * (INNER_W / 2 - 6) * (1 - stiff * 0.75)} 0`}
          style={`stroke-width:${(0.8 + stiff * 1.8).toFixed(2)}`}
        />
        <rect class="shear-readout" x={INNER_X + 2} y={BOTTOM_Y - liquidH + 2} width={INNER_W - 4} height="9" rx="3" />
        <text x={INNER_X + INNER_W / 2} y={BOTTOM_Y - liquidH + 8.4} text-anchor="middle">
          {Math.round(shear.strength * 100)}% · {formatReading(shear.tipSpeedMS, 2)} m/s
        </text>
      </g>
    {/if}
    {#if partitionEffect?.headspacePartition}
      <!-- GUI-099 ANIM-5: a volatile moving between the liquid and the gas
           above it under Henry's law. The band's opacity IS the share of
           the species' whole inventory now in the headspace, so a gas that
           barely leaves the water tints almost nothing; the arrows only
           say which way this step went. -->
      {@const part = partitionEffect.headspacePartition}
      {@const tint = partitionTint(part.gasFraction)}
      {@const partTop = Math.max(10, liquidTopY - 20)}
      <g
        class="headspace-partition"
        data-gas-fraction={part.gasFraction.toFixed(4)}
        data-partition-moles={part.moles.toExponential(3)}
        data-partial-pressure-pa={Math.round(part.partialPressurePa)}
        data-henry-mol-per-l-atm={part.henryMolPerLAtm.toExponential(3)}
        data-partition-direction={part.toGas ? "to-gas" : "to-liquid"}
        data-partition-tint={tint.toFixed(3)}
        aria-label={t("{percent}% of the {species} is in the headspace at {pressure} kPa", {
          percent: Math.round(part.gasFraction * 100),
          species: t(part.species),
          pressure: formatReading(part.partialPressurePa / 1000, 2),
        })}
      >
        <rect
          class="partition-band"
          x={INNER_X + 1}
          y={partTop}
          width={INNER_W - 2}
          height={Math.max(3, liquidTopY - partTop)}
          style={`opacity:${tint.toFixed(3)}`}
        />
        {#each [34, 50, 66] as x, i (x)}
          <path
            class="partition-arrow"
            d={part.toGas
              ? `M ${x} ${liquidTopY - 1} L ${x} ${liquidTopY - 8} M ${x - 2.4} ${liquidTopY - 5.4} L ${x} ${liquidTopY - 8} L ${x + 2.4} ${liquidTopY - 5.4}`
              : `M ${x} ${liquidTopY - 8} L ${x} ${liquidTopY - 1} M ${x - 2.4} ${liquidTopY - 3.6} L ${x} ${liquidTopY - 1} L ${x + 2.4} ${liquidTopY - 3.6}`}
            style={`animation-delay:${(i * 0.3).toFixed(2)}s`}
          />
        {/each}
        {#if part.source}<title>{engineText(part.source)}</title>{/if}
      </g>
    {/if}
    {#if headspaceSettledEffect?.headspaceEquilibrium}
      <!-- GUI-099 ANIM-5: the gauge and the piston agreeing. The pressure
           and the amount holding it are the two numbers the settled
           headspace is, and the lid above is drawn from the same headspace,
           so a reader can check one against the other. -->
      {@const eq = headspaceSettledEffect.headspaceEquilibrium}
      {@const gaugeY = Math.max(2, liquidTopY - 16)}
      <g
        class="headspace-settled"
        data-settled-pressure-pa={Math.round(eq.pressurePa)}
        data-settled-moles={eq.totalMoles.toExponential(3)}
        data-settled-intensity={headspaceSettledEffect.magnitude.toFixed(3)}
        aria-label={t("headspace settled at {pressure} kPa holding {moles} mol", {
          pressure: formatReading(eq.pressurePa / 1000, 1),
          moles: formatReading(eq.totalMoles, 4),
        })}
      >
        <rect x={INNER_X + 2} y={gaugeY} width={INNER_W - 4} height="13" rx="3" />
        <text x={INNER_X + INNER_W / 2} y={gaugeY + 5.6} text-anchor="middle">⇄ {formatReading(eq.pressurePa / 1000, 1)} kPa</text>
        <text x={INNER_X + INNER_W / 2} y={gaugeY + 10.6} text-anchor="middle">{formatReading(eq.totalMoles, 4)} mol</text>
      </g>
    {/if}
    {#if vessel.boundary === "sealed"}
      <rect class="lid" x="10" y="9" width="80" height="5" rx="2">
        <title>{t("sealed")}</title>
      </rect>
    {:else if vessel.boundary === "pressure_controlled"}
      <!-- A floating piston: the lid that moves to hold the set pressure.
           Its height is the volume the trapped gas occupies at that
           pressure — squeeze it and the piston comes down. -->
      <g
        class="piston-assembly"
        data-piston-y={pistonY.toFixed(2)}
        data-headspace-l={headspace.volumeL.toExponential(3)}
        data-headspace-source={headspace.source}
      >
        <rect class="lid" x="14" y={pistonY} width="72" height="4" rx="1">
          <title>{t("{litres} L of headspace gas at {pressure} kPa", {
            litres: formatReading(headspace.volumeL, 3),
            pressure: formatReading(headspace.pressurePa / 1000, 1),
          })}</title>
        </rect>
        <line class="piston" x1="50" y1={Math.max(0, pistonY - 12)} x2="50" y2={pistonY} />
        <line class="piston" x1="42" y1={Math.max(0, pistonY - 12)} x2="58" y2={Math.max(0, pistonY - 12)} />
      </g>
    {:else if vessel.boundary === "swept"}
      <!-- Carrier gas in one side, out the other. -->
      <!-- GUI-099 ANIM-8: the arrows were static whatever the sweep, so a
           purge at half an atmosphere and one at five drew the same
           picture. The cycle is now the engine's own sweep pressure. -->
      {@const sweepPa = sweepEffect?.sweep?.pressurePa ?? 0}
      {@const sweepPeriod = sweepPeriodS(sweepPa)}
      <g
        class="sweep"
        class:swept-live={sweepPa > 0}
        data-sweep-pressure-pa={Math.round(sweepPa)}
        data-sweep-period-s={sweepPeriod.toFixed(2)}
        style={`--sweep-period:${sweepPeriod.toFixed(2)}s`}
      >
        <line x1="2" y1="18" x2="30" y2="18" />
        <path d="M 30 18 l -5 -3 v 6 z" />
        <line x1="70" y1="12" x2="98" y2="12" />
        <path d="M 98 12 l -5 -3 v 6 z" />
        <title>{sweepPa > 0
          ? t("swept with carrier gas at {pressure} kPa", { pressure: formatReading(sweepPa / 1000, 1) })
          : t("swept with carrier gas")}</title>
      </g>
    {/if}
  </svg>
  <LiquidFx
    {vessel}
    geometry={geom}
    effects={arriving}
    {pourOut}
    {pourIn}
    {waterline}
    onphase={(phase) => {
      liquidPhase = phase;
      const fresh = phase.landed.filter((id) => landings[id] === undefined);
      if (fresh.length > 0) landings = { ...landings, ...Object.fromEntries(fresh.map((id) => [id, Date.now()])) };
    }}
  />
  <VesselFx
    plan={fxPlan}
    geometry={geom}
    benchY={FOOTING_Y + 2.5}
    seed={vessel.id + 1}
    {waterline}
    onlive={(value) => (fxLive = value)}
  />
  {#if ignitionEffect && gpuIgnition}
    {#if gpuMetricsRegistry}
      <span class="ignition-flame-gpu" aria-hidden="true">
        <IgnitionFlameCanvas
          effect={ignitionEffect}
          vesselIdentity={vessel.id}
          gpu={gpuIgnition}
          metricsRegistry={gpuMetricsRegistry}
          onfallbackchange={(visible) => (ignitionFallbackVisible = visible)}
        />
      </span>
    {/if}
  {/if}
  </button>

  {#if dropReady}<span class="drop-hint">{t("add here")}</span>{/if}

  <span class="observation-status" role="status" aria-live="polite" aria-atomic="true">{t(vessel.words)}</span>

  <figcaption class="caption">
    <span class="caption-heading">
      <span class="label">{t(vessel.label)} v{vessel.id + 1}</span>
      {#if register !== "lv1" && onreadings}
        <button type="button" class="readings-toggle" aria-expanded={readingsOpen}
          aria-label={t("Measurements for v{vessel}", { vessel: vessel.id + 1 })}
          title={t("Measurements for v{vessel}", { vessel: vessel.id + 1 })}
          onclick={() => onreadings?.(vessel.id)}><ToolIcon name="thermometer" /></button>
      {/if}
    </span>
    {#if instrumentReadout}
      <!-- Decorative to a screen reader on purpose: the same reading is
           already a line in the journal, which is a live region, and the
           instrument's own aria-label sits on the drawing above. A third
           announcement of one number is noise. -->
      <span
        class="instrument-readout"
        data-instrument={instrumentReadout.kind}
        data-reading={instrumentReadout.value.toFixed(4)}
        data-reading-unit={instrumentReadout.unit}
        data-reading-ms={INSTRUMENT_READING_MS}
        aria-hidden="true"
      >
        <span class="readout-glyph">{instrumentReadout.glyph}</span>
        <strong class="readout-value">{formatReading(instrumentReadout.value, instrumentReadout.digits)}</strong>
        {#if instrumentReadout.unit && instrumentReadout.unit !== instrumentReadout.glyph}
          <small class="readout-unit">{instrumentReadout.unit}</small>
        {/if}
      </span>
    {/if}
    {#if vessel.gel}
      <small class="gel-status">{Math.round(vessel.gel.gelled_fraction * 100)}% {t("of polymer gelled")}</small>
    {/if}
    {#if spectralGaps.length > 0}
      <!-- GUI-119. The hatch on the glass says THAT the colour is
           incomplete; this says WHAT is missing, in the row the reader
           already reads the vessel's standing numbers from. A readout,
           not a warning: nothing has gone wrong on the bench, the model
           simply has no spectrum for these species and declines to
           pretend otherwise. -->
      <span
        class="persistent-readout spectral-gap-readout"
        data-gaps={spectralGaps.join(",")}
        aria-label={t("the computed colour is incomplete: no absorption spectrum for {species}", {
          species: spectralGaps.map(tOpticalSpeciesName).join(", "),
        })}
        title={t("The hatching on the liquid marks the part of the colour the model could not compute. It says something about the model, not about the liquid.")}
      >
        <small>{t("colour incomplete")}</small>
        <strong>{spectralGaps.map(tOpticalSpeciesName).join(", ")}</strong>
      </span>
    {/if}
    {#if opticalPhGaps.length > 0}
      <span
        class="persistent-readout optical-ph-gap-readout"
        data-ph-gaps={opticalPhGaps.join(",")}
        aria-label={t("the computed colour is incomplete: pH is missing or invalid for {species}", {
          species: opticalPhGaps.map(tOpticalSpeciesName).join(", "),
        })}
        title={t("The hatching on the liquid marks the part of the colour the model could not compute. It says something about the model, not about the liquid.")}
      >
        <small>{t("colour needs pH")}</small>
        <strong>{opticalPhGaps.map(tOpticalSpeciesName).join(", ")}</strong>
      </span>
    {/if}
    {#each persistentEnzymeReadouts as progress (progress.material + progress.family)}
      <span
        class="persistent-readout"
        aria-label={t("{family} enzyme model: {percent}% of {substrate} converted in {material}", {
          family: t(progress.family),
          percent: progress.percent,
          substrate: t(progress.substrate),
          material: t(progress.material),
        })}
      >
        <small>{t(progress.family)} · {t("enzyme conversion")}</small>
        <strong>{progress.percent}%</strong>
      </span>
    {/each}
    {#each persistentCorrosionReadouts as progress (progress.metal)}
      <span
        class="persistent-readout corrosion-readout"
        data-corroded-fraction={progress.fraction.toFixed(4)}
        aria-label={t("{percent}% of tracked {metal} is locked in modeled oxide; current contents, not corrosion rate or history", {
          percent: progress.percent,
          metal: t(progress.metal),
        })}
        title={t("Oxide added directly is indistinguishable from oxide formed here.")}
      >
        <small>{t(progress.metal)} · {t("metal in oxide")}</small>
        <strong>{progress.percent}%</strong>
      </span>
    {/each}
    {#each persistentAdsorptionReadouts as progress (progress.sorbent + progress.sorbate)}
      <span
        class="persistent-readout adsorption-readout"
        data-held-fraction={progress.heldFraction.toFixed(4)}
        data-loading-mg-per-g={progress.loading_mg_per_g?.toFixed(2)}
        aria-label={t("{percent}% of {sorbate} held on {sorbent}; {dissolved} mg still dissolved; equilibrium, not removal rate", {
          percent: progress.heldPercent,
          sorbate: t(progress.sorbate),
          sorbent: t(progress.sorbent),
          dissolved: progress.still_dissolved_mg.toFixed(2),
        })}
        title={`${progress.boundary} · ${progress.provenance}`}
      >
        <small>{t(progress.sorbent)} · {t("dye held at equilibrium")}</small>
        <strong>{progress.heldPercent}%</strong>
        <span>{progress.held_mg.toFixed(1)} mg {t("held")} · {progress.still_dissolved_mg.toFixed(1)} mg {t("still dissolved")}</span>
        {#if progress.loading_mg_per_g != null}
          <em>{progress.loading_mg_per_g.toFixed(1)} mg/g · {t("parameters pending review")}</em>
        {/if}
      </span>
    {/each}
    {#each persistentPartitionReadouts as split (split.species)}
      <span
        class="persistent-readout partition-readout"
        data-fraction-lower={split.fractionLower.toFixed(4)}
        aria-label={t("At equilibrium, {lower}% of {species} is in lower {lowerSolvent}; {upper}% is in upper {upperSolvent}", {
          lower: split.lowerPercent,
          species: t(split.species),
          lowerSolvent: t(split.lower_solvent),
          upper: split.upperPercent,
          upperSolvent: t(split.upper_solvent),
        })}
        title={`${split.boundary} · ${split.provenance}`}
      >
        <small>{typesetFormula(t(split.species))} · {t("equilibrium split")}</small>
        <strong>{split.lowerPercent}% ↓ / {split.upperPercent}% ↑</strong>
        <span>{t(split.lower_solvent)} / {t(split.upper_solvent)}</span>
      </span>
    {/each}
    {#each vessel.electrodes ?? [] as electrode (electrode.label)}
      <span
        class="persistent-readout electrode-authority-readout"
        data-electrode={electrode.label}
        data-potential-v={electrode.interfacial_potential_v?.toFixed(6)}
        data-surface-species={electrode.surface_species?.length ?? 0}
        aria-label={t("Electrode {label}: {material}, area {area} square metres, roughness {roughness}", {
          label: t(electrode.label),
          material: t(electrode.material),
          area: electrode.geometric_area_m2.toExponential(3),
          roughness: electrode.roughness.toFixed(2),
        })}
      >
        <small>{t(electrode.label)} · {t(electrode.material)}</small>
        {#if electrode.interfacial_potential_v != null}
          <strong>{electrode.interfacial_potential_v.toFixed(4)} V</strong>
        {:else}
          <strong>{t("potential unavailable")}</strong>
        {/if}
        <span>{electrode.geometric_area_m2.toExponential(2)} m² · R<sub>a</sub> {electrode.roughness.toFixed(2)}</span>
        {#if electrode.surface_preparation}<em>{t(electrode.surface_preparation)}</em>{/if}
        {#each electrode.surface_species ?? [] as state (state.reaction_id + state.species)}
          <span>{typesetFormula(t(state.species))} @ {t(state.reaction_id)}: {state.concentration_mol_per_m3.toPrecision(4)} mol/m³</span>
        {/each}
        {#if electrode.diagnostics}
          <span>{t("terminal / interface potential")}: {electrode.diagnostics.balance.terminal_potential_v.toFixed(4)} / {electrode.diagnostics.balance.electrode_potential_v.toFixed(4)} V</span>
          {#each electrode.diagnostics.balance.partial_currents as partial (partial.reaction_id)}
            <span data-partial-current={partial.reaction_id}>{t(partial.reaction_id)}: {partial.current_density_a_per_m2.toPrecision(4)} A/m²{partial.parameter_record_id ? ` · ${partial.parameter_record_id}` : ""}</span>
          {/each}
          {#each electrode.diagnostics.interfacial_conditions as condition (condition.reaction_id + condition.species)}
            <span data-surface-activity={condition.species}>{typesetFormula(t(condition.species))} a<sub>s</sub> {condition.surface_activity.toPrecision(4)} / a<sub>b</sub> {condition.bulk_activity.toPrecision(4)}{condition.depleted_at_surface ? ` · ${t("transport limited")}` : ""}</span>
          {/each}
          {#each electrode.diagnostics.applied_parameters as parameters (parameters.reaction_id)}
            <em data-potential-frame={parameters.nominal.transition_potential_frame?.kind ?? "overpotential"}>
              {t("potential frame")}: {t(parameters.nominal.transition_potential_frame?.kind ?? "overpotential")}
              · {t("parameter bounds")}: {parameters.parameter_envelope || parameters.directional_tafel_envelope ? t("available") : t("not available")}
              {parameters.relative_uncertainty != null ? ` · ±${(parameters.relative_uncertainty * 100).toFixed(1)}%` : ""}
            </em>
          {/each}
          <em data-film-diagnostics="unavailable">{t("film diagnostics")}: {t("not available for this runtime solve")}</em>
          <em data-fit-diagnostics="unavailable">{t("fit diagnostics")}: {t("not available for this runtime solve")}</em>
          {#if electrode.diagnostics.inventory_limited}<strong>{t("inventory limited")}</strong>{/if}
          {#if electrode.diagnostics.boundary}<em>{electrode.diagnostics.boundary}</em>{/if}
        {/if}
      </span>
    {/each}
    {#if apparatusTitle}
      <span
        class="apparatus-status"
        class:running={apparatusOperating}
        title={apparatusRelationship ?? undefined}
      >
        <span class="status-light" aria-hidden="true"></span>
        <strong>{t(apparatusTitle)}</strong>
        <small>{t(apparatusOperating ? "running…" : "ready")}</small>
      </span>
    {/if}
  </figcaption>
</figure>

<style>
  .vessel {
    box-sizing: border-box;
    inline-size: calc(var(--glass-width) + 0.8rem + 2px);
    margin: 0;
    position: relative;
    padding: 0.4rem;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 0.4rem;
    border: 1px solid transparent;
    border-radius: 16px;
    transition:
      transform 160ms ease,
      border-color 160ms ease,
      background-color 160ms ease,
      box-shadow 160ms ease;
  }
  .glassbtn {
    background: none;
    border: 0;
    padding: 0;
    color: inherit;
    font: inherit;
    cursor: pointer;
    display: block;
    border-radius: 12px;
    transform-origin: 52% 78%;
    /* Not `transform`, which every button eases: a carried glass is placed
       frame by frame and would trail 160 ms behind its own stream. */
    transition: box-shadow 160ms ease;
    position: relative;
    /* The animated layer's back canvas sits at z -1: behind the drawing,
       never behind the bench. */
    isolation: isolate;
  }
  /* Opacity rather than display: the marks keep their tooltips and labels,
     and their animations are paused because nobody can see them. */
  .fx-foam .foam-fill,
  .fx-foam .foam-cell,
  .fx-foam .foam-overflow,
  .fx-gas :global(.gas-production),
  .fx-gas .rolling-boil .boil-bubble,
  .fx-gas .fermenting .ferment-bubble,
  .fx-gas .vent,
  .fx-vapour .steam,
  .fx-grains .precipitating .falling,
  .fx-grains .dissolving-grains .dissolving,
  .fx-flame .flame,
  .fx-burst .burst {
    opacity: 0;
    animation: none;
  }
  /* The liquid layer paints these while it runs, from the same numbers. */
  .fx-liquid .glass-tint,
  .fx-liquid .scene-liquid-layer,
  .fx-liquid .meniscus,
  .fx-liquid .meniscus-shade,
  .fx-liquid .liquid-depth,
  .fx-liquid .liquid-edge,
  .fx-liquid .turbidity-veil,
  .fx-liquid .spectral-gap,
  .fx-liquid .partition-marker,
  .fx-liquid .splash,
  .fx-liquid .swirl,
  .fx-liquid .stirrer,
  /* What the mixture does cannot be seen before the mixture is there. */
  .awaiting-pour .foam-fill,
  .awaiting-pour .foam-cell,
  .awaiting-pour .foam-overflow,
  .awaiting-pour :global(.gas-production),
  .awaiting-pour .vent,
  .awaiting-pour .steam,
  .awaiting-pour .precipitating .falling,
  .awaiting-pour .mix-thermal,
  .awaiting-solid .scene-solid,
  .awaiting-solid .solid-rim {
    opacity: 0;
    animation: none;
  }
  .ignition-flame-gpu {
    position: absolute;
    z-index: 2;
    left: 50%;
    top: -4px;
    width: 48px;
    height: 56px;
    transform: translateX(-50%);
    pointer-events: none;
  }
  .glassbtn.pouring { animation: vessel-pour 1.5s cubic-bezier(.3,.05,.3,1) both; }
  @keyframes vessel-pour {
    0%, 100% { transform: rotate(0deg) translateY(0); }
    25%, 70% { transform: rotate(var(--pour-angle)) translateY(-3px); }
  }
  .selection-ring {
    fill: color-mix(in srgb, var(--action) 20%, transparent);
    stroke: var(--action);
    stroke-width: 1.5;
    opacity: 0;
    transition: opacity 160ms ease;
  }
  .vessel:hover .selection-ring { opacity: 0.35; }
  .vessel.selected .selection-ring { opacity: 1; }
  /* Both marks lie on the counter, and the glass has left it. */
  .vessel.aloft .bench-footing,
  .vessel.aloft .shadow,
  .vessel.aloft .selection-ring { opacity: 0; }
  .vessel.selected .label {
    color: var(--on-accent);
    background: var(--action);
  }
  .vessel.drop-ready {
    border-color: var(--good);
    background: color-mix(in srgb, var(--success) 18%, transparent);
    box-shadow: 0 0 0 4px color-mix(in srgb, var(--success) 14%, transparent);
  }
  .vessel.workstation-target .glassbtn {
    box-shadow:
      0 0 0 2px color-mix(in srgb, var(--instrument) 42%, transparent),
      0 9px 20px var(--shadow);
  }
  .vessel.transfer-target {
    border-color: var(--instrument);
    background: color-mix(in srgb, var(--instrument) 14%, transparent);
    box-shadow: 0 0 0 3px color-mix(in srgb, var(--instrument) 13%, transparent);
    animation: target-breathe 1.4s ease-in-out infinite alternate;
  }
  @keyframes target-breathe {
    to { box-shadow: 0 0 0 6px color-mix(in srgb, var(--instrument) 7%, transparent); }
  }
  .drop-hint {
    position: absolute;
    top: -1.5rem;
    left: 50%;
    translate: -50% 0;
    padding: 0.2rem 0.5rem;
    border-radius: 999px;
    color: var(--surface);
    background: var(--success);
    font-size: 0.65rem;
    font-weight: 750;
    white-space: nowrap;
  }
  svg {
    height: auto;
  }
  .glassbtn > svg {
    display: block;
  }
  .glassbtn > svg.releasing-vapour,
  .glassbtn > svg.overflowing-foam {
    overflow: visible;
  }
  .glass {
    fill: none;
    stroke: var(--glass-line);
    stroke-width: 2.6;
    stroke-linecap: round;
  }
  /* A wall of glass has two surfaces and light between them. */
  .glass-shine {
    fill: none;
    stroke: var(--glass-shine);
    stroke-width: 0.9;
    stroke-linecap: round;
    opacity: 0.72;
    pointer-events: none;
  }
  .glass-rim {
    fill: color-mix(in srgb, var(--glass-shine) 16%, transparent);
    stroke: var(--glass-line);
    stroke-width: 0.9;
    opacity: 0.85;
    pointer-events: none;
  }
  .liquid-edge { pointer-events: none; }
  .liquid-edge path {
    fill: none;
    stroke: var(--liquid-edge);
  }
  .liquid-edge .wide { stroke-width: 11; opacity: 0.1; }
  .liquid-edge .fine { stroke-width: 4.2; opacity: 0.2; }
  .tick {
    stroke: var(--edge-strong);
    stroke-width: 0.8;
    opacity: 0.7;
  }
  .tick-label {
    font-size: 5.5px;
    fill: var(--dim);
    font-family: sans-serif;
  }
  .sheen {
    fill: none;
    stroke: var(--cloud);
    stroke-width: 1.6;
    stroke-linecap: round;
    opacity: 0.22;
  }
  .sheen.faint {
    stroke-width: 1;
    opacity: 0.12;
  }
  .solid-rim {
    stroke: rgb(255 255 255 / 30%);
    stroke-width: 1;
  }
  .corrosion-marker {
    pointer-events: none;
    fill: #a84f28;
    fill-opacity: var(--corrosion-strength);
    stroke: #71341d;
    stroke-width: 1;
    stroke-dasharray: 1.5 2.5;
  }
  .adsorption-marker {
    pointer-events: none;
    fill: #f0b34b;
    stroke: #6e4b16;
    stroke-width: .6;
  }
  .partition-marker {
    pointer-events: none;
    fill: var(--discovery);
    stroke: color-mix(in srgb, var(--discovery) 62%, var(--ink));
    stroke-width: .4;
    opacity: .82;
  }
  .bulk-object {
    stroke: color-mix(in srgb, var(--ink) 58%, transparent);
    stroke-width: 0.75;
    filter: drop-shadow(0 1px 1px var(--shadow));
  }
  .bulk-object.floating {
    transform-box: fill-box;
    transform-origin: center;
    animation: object-bob 2.8s ease-in-out infinite alternate;
  }
  /* GUI-131. Three states, and each says WHY it is that state.

     Rigid is drawn, not omitted: the reader is being shown that heat
     reached this block and it did not move, which is half of
     `chains-slide-networks-do-not` and the half a blank space cannot
     make. */
  .polymer-strand {
    fill: none;
    stroke: color-mix(in srgb, var(--ink) 62%, transparent);
    stroke-width: 0.5;
    stroke-linecap: round;
  }
  .polymer-link {
    stroke: color-mix(in srgb, var(--ink) 72%, transparent);
    stroke-width: 0.45;
  }
  /* Softened: the chains slide PAST one another, each on its own phase.
     Sliding together would draw the network's answer with the chains'
     line work. A network never reaches this class — the engine does not
     emit `softened` for a cross-linked recipe — and the `:not(.network)`
     guard says so in the stylesheet as well, because a rule that relies
     on data being well-formed is a rule that breaks quietly. */
  .polymer-state.softened:not(.network) .polymer-strand.chain {
    animation: chain-slide 2.6s ease-in-out var(--phase, 0s) infinite alternate;
  }
  /* Charred does not undo, so it does not animate: the structure is
     broken into fragments and left there. */
  .polymer-state.charred .polymer-strand,
  .polymer-state.charred .polymer-link {
    stroke: color-mix(in srgb, #1b1410 78%, transparent);
    stroke-dasharray: 1.4 1.1;
    animation: none;
  }
  @keyframes chain-slide {
    from { transform: translateX(calc(var(--slide) * -1)); }
    to { transform: translateX(var(--slide)); }
  }
  .persistent-coating {
    pointer-events: none;
    stroke-width: 2;
    stroke-dasharray: 2 1;
  }
  .persistent-coating.paint {
    stroke: #3f78a8;
  }
  .persistent-coating.passive {
    stroke: rgb(196 225 235 / 70%);
    stroke-width: 1.2;
  }
  .prepared-object {
    stroke: color-mix(in srgb, var(--ink) 55%, transparent);
    stroke-width: 0.8;
    filter: drop-shadow(0 1px 1px var(--shadow));
  }
  .osmosis-readout path {
    fill: none;
    stroke: #2576a8;
    stroke-width: 1.2;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
  .osmosis-readout text {
    fill: var(--ink);
    font-size: 5px;
    font-variant-numeric: tabular-nums;
  }
  .gel-body > path:first-of-type {
    fill: #9f8bd7;
    fill-opacity: var(--gel-opacity);
    stroke: #7865b2;
    stroke-width: 1.1;
    stroke-opacity: 0.72;
  }
  .gel-strand {
    fill: none;
    stroke: #e8e0ff;
    stroke-width: 1.3;
    stroke-linecap: round;
    opacity: 0.65;
  }
  .soap-scum {
    fill: none;
    stroke: #ded8c7;
    stroke-width: 3;
    stroke-linecap: round;
    opacity: 0.9;
  }
  .lemon-paper-mark rect { fill: #f4f0df; stroke: #9e957b; stroke-width: 0.6; }
  .lemon-paper-mark path { fill: none; stroke: #d9cf9c; stroke-width: 1.4; opacity: 0.25; }
  .lemon-paper-mark path.browned { stroke: #7a431e; opacity: var(--mark-opacity); }
  @keyframes object-bob {
    to { transform: translateY(-1.2px) rotate(1.5deg); }
  }
  .vent {
    fill: none;
    stroke: var(--cloud);
    stroke-width: 1.2;
    stroke-linecap: round;
    opacity: 0;
    animation: vent-rise 1.6s ease-out infinite;
  }
  @keyframes vent-rise {
    0% {
      opacity: 0;
      transform: translateY(4px);
    }
    30% {
      opacity: 0.5;
    }
    100% {
      opacity: 0;
      transform: translateY(-6px);
    }
  }
  .drip {
    fill: var(--cool);
    animation: drip-fall 0.8s ease-in infinite;
  }
  @keyframes drip-fall {
    0% {
      opacity: 0;
      transform: translateY(0);
    }
    15% {
      opacity: 0.9;
    }
    90% {
      opacity: 0.9;
      transform: translateY(var(--fall-to, 90px));
    }
    100% {
      opacity: 0;
      transform: translateY(var(--fall-to, 90px));
    }
  }
  .swirl {
    fill: none;
    stroke: var(--cloud);
    stroke-width: 1.3;
    stroke-dasharray: 6 5;
    opacity: 0.45;
    animation: swirl-turn var(--swirl-duration, 2s) linear forwards;
  }
  .stirrer {
    transform-origin: center;
    animation: stir-tool var(--stir-duration, 1s) linear infinite;
  }
  .stirrer rect { fill: var(--surface); stroke: var(--edge-strong); stroke-width: 1.2; }
  .stir-plate circle { fill: var(--action); }
  .stir-plate rect { fill: color-mix(in srgb, var(--instrument) 28%, var(--edge-strong)); stroke: var(--edge-strong); stroke-width: 1; }
  @keyframes stir-tool { to { transform: rotate(360deg); } }
  .heater rect { fill: color-mix(in srgb, var(--hot) 40%, var(--edge-strong)); }
  .heat-wave { fill: none; stroke: var(--hot); stroke-width: 1.2; opacity: 0; animation: heat-rise var(--heat-duration, 1.5s) ease-out infinite; }
  @keyframes heat-rise { 0% { opacity: 0; transform: translateY(4px); } 35% { opacity: var(--heat-opacity, 0.5); } 100% { opacity: 0; transform: translateY(-8px); } }
  .burst path { fill: var(--edge-strong); transform-box: fill-box; transform-origin: center; animation: shard-fly 1.1s cubic-bezier(.12,.65,.25,1) var(--shard-delay, 0s) forwards; }
  .burst path:nth-child(2n) { fill: var(--cloud); }
  .burst circle { fill: none; stroke: var(--danger); stroke-width: 3; opacity: 0; animation: pressure-wave 0.9s ease-out forwards; }
  /* A second edge, behind the first: a pressure wave is a front with
     depth, and one ring reads as a drawn circle. */
  .burst circle.second { stroke-width: 1.6; animation: pressure-wave 0.9s ease-out 0.16s forwards; }
  /* The part a reader catches without looking straight at it. Short
     enough that it is a flash and not a glow. */
  .burst circle.flash { fill: var(--cloud); stroke: none; opacity: 0; animation: burst-flash 0.28s ease-out forwards; }
  /* `--reach` and `--spin` are per shard, so the star is a burst rather
     than a snowflake: eight identical shards at eight fixed angles is
     what this replaces. */
  @keyframes shard-fly { to { opacity: 0; transform: rotate(var(--angle)) translateX(calc(var(--burst-distance) * var(--reach, 1))) rotate(var(--spin, 220deg)); } }
  @keyframes burst-flash { 0% { opacity: 0.85; } 100% { opacity: 0; } }
  @keyframes pressure-wave { 0% { opacity: 0.8; transform: scale(0.25); transform-origin: 50px 65px; } 100% { opacity: 0; transform: scale(2.1); transform-origin: 50px 65px; } }
  .vessel.bursting { animation: burst-shock 0.42s linear 2; }
  @keyframes burst-shock { 25% { transform: translate(-5px, 1px) rotate(-1deg); } 75% { transform: translate(5px, -1px) rotate(1deg); } }
  @keyframes swirl-turn {
    0% {
      stroke-dashoffset: 0;
      opacity: 0.45;
    }
    100% {
      stroke-dashoffset: -44;
      opacity: 0;
    }
  }
  .splash ellipse {
    fill: none;
    stroke: var(--cloud);
    stroke-width: 1.1;
    opacity: 0;
    transform-box: fill-box;
    transform-origin: center;
    animation: splash-ring 0.9s ease-out forwards;
  }
  @keyframes splash-ring {
    0% {
      opacity: 0.55;
      transform: scale(0.4);
    }
    100% {
      opacity: 0;
      transform: scale(1.25);
    }
  }
  .shadow {
    fill: var(--shadow, rgb(0 0 0 / 30%));
  }
  /* Gradient stops carry theme tokens, which a presentation ATTRIBUTE
     cannot hold: var() is only legal in a declaration. */
  .glass-wall {
    stop-color: var(--glass-wall);
  }
  .glass-core {
    stop-color: var(--glass-core);
  }
  .glass-specular {
    stop-color: var(--glass-specular);
  }
  .glass-depth {
    stop-color: var(--glass-depth);
  }
  /* The liquid surface. A single 1-unit line was a scratch at 150 px and
     is a scratch three times as long at 257 px; a meniscus is a lit lip
     with a shaded underside, so it is drawn as two strokes. Geometry
     only — the height it sits at is the engine's volume. */
  .meniscus {
    fill: color-mix(in srgb, var(--glass-shine) 58%, transparent);
    stroke: var(--glass-shine);
    stroke-width: 0.6;
    opacity: 0.8;
    pointer-events: none;
  }
  .meniscus-shade {
    fill: none;
    stroke: var(--liquid-edge);
    stroke-width: 0.9;
    opacity: 0.55;
    pointer-events: none;
  }
  /* GUI-119. The hatch over a colour the model could not finish. Both
     strokes are glass tokens rather than fixed colours, so the mark reads
     on the light, dark and high-contrast benches; neither carries a hue,
     because the signal is the ABSENCE of a computed colour and any tint
     here would be a chemistry claim the engine explicitly declined to
     make. Not a warning either: no red, no flashing, no icon. */
  .gap-hatch-under {
    fill: none;
    stroke: var(--glass-depth);
    stroke-width: 1.5;
    opacity: 0.36;
  }
  .gap-hatch-over {
    fill: none;
    stroke: var(--glass-specular);
    stroke-width: 1.5;
    opacity: 0.46;
  }
  /* The hatch keeps its pointer events: the reader who wonders what the
     texture is points AT the texture, and its own title is the answer.
     The vessel's sentence is not lost — it is the figure's aria-label and
     the live observation line under the drawing. */
  .spectral-gap-readout strong,
  .optical-ph-gap-readout strong {
    font-weight: 600;
  }
  /* Turbidity is the engine's `cloudiness`, and light from the deposit
     has crossed the whole suspension before it reaches the eye. */
  .turbidity-veil {
    pointer-events: none;
  }
  .computed-glow {
    opacity: calc(0.18 + var(--glow-strength) * 0.68);
    filter: blur(2px);
    pointer-events: none;
  }
  .swollen-snow path {
    fill: color-mix(in srgb, #f8fbff 86%, #a9dcf0);
    stroke: color-mix(in srgb, #8fc6db 65%, var(--edge));
    stroke-width: 0.7;
  }
  .swollen-snow circle {
    fill: #ffffff;
    opacity: 0.85;
  }
  /* Liquid and deposits move smoothly between computed states — the
     motion is presentation only; every keyframe endpoint is engine data. */
  svg rect {
    transition:
      y 0.5s ease,
      height 0.5s ease,
      fill 0.5s ease,
      opacity 0.5s ease;
  }
  /* The liquid's own movement is `LiquidFx`: a second one here would show as
     a ghost of the old level, and as a blink when the layer hands back. */
  svg .scene-liquid-layer,
  svg .liquid-depth,
  svg .turbidity-veil,
  svg clipPath rect { transition: none; }
  @media (prefers-reduced-motion: reduce) {
    svg rect {
      transition: none;
    }
  }
  .lid {
    fill: var(--edge-strong);
  }
  .piston {
    stroke: var(--edge-strong);
    stroke-width: 2;
  }
  .sweep line {
    stroke: var(--dim);
    stroke-width: 1.2;
  }
  .sweep path {
    fill: var(--dim);
  }
  .metallic {
    stroke: var(--ink);
    stroke-width: 0.6;
    stroke-dasharray: 3 1.5;
  }
  .bubble {
    fill: none;
    stroke: var(--dim);
    stroke-width: 0.8;
    animation: rise 2.2s linear infinite;
  }
  .electrode-bubble {
    fill: color-mix(in srgb, white 48%, var(--cool));
    fill-opacity: .38;
    stroke: color-mix(in srgb, var(--ink) 61%, var(--cool));
    stroke-width: .54;
    transform-box: fill-box;
    transform-origin: center;
    animation: electrode-rise var(--electrode-period) var(--electrode-delay) linear infinite;
  }
  @keyframes electrode-rise {
    0% { opacity: 0; transform: scale(.35); }
    15% { opacity: .93; transform: scale(.85); }
    84% { opacity: 1; }
    100% { opacity: 0; transform: translateY(calc(-1 * var(--electrode-rise))) scale(1.05); }
  }
  .foam-gradient-top { stop-color: color-mix(in srgb, white 63%, var(--foam-colour)); }
  .foam-gradient-cell { stop-color: color-mix(in srgb, white 32%, var(--foam-colour)); }
  .foam-gradient-base { stop-color: color-mix(in srgb, var(--foam-colour) 72%, var(--cool)); }
  .foam-fill {
    stroke: color-mix(in srgb, var(--foam-colour) 44%, var(--ink));
    stroke-width: 0.68;
  }
  .foam-state.changing {
    animation: foam-resize 920ms cubic-bezier(.18, .72, .24, 1) both;
  }
  .foam-cell {
    fill: color-mix(in srgb, white 46%, transparent);
    stroke: color-mix(in srgb, var(--foam-colour) 63%, var(--ink));
    stroke-width: 0.52;
    transform-box: fill-box;
    transform-origin: center;
  }
  .foam-state.changing .foam-cell {
    animation: foam-pop var(--pop-period, 2s) ease-in-out var(--pop-delay, 0s) infinite;
  }
  .foam-cell.crown {
    fill: color-mix(in srgb, white 77%, var(--foam-colour));
    stroke-width: 0.62;
  }
  .surface-particle {
    fill: #31261f;
    stroke: #0f0d0b;
    stroke-width: 0.25;
  }
  .surface-particles.spreading {
    animation: surface-spread 780ms cubic-bezier(.16, .82, .2, 1) both;
  }
  .surface-colour-streak {
    fill: none;
    stroke: var(--spot-colour);
    stroke-width: 2.1;
    stroke-linecap: round;
    opacity: 0.82;
  }
  .surface-colour-drop {
    fill: var(--spot-colour);
    stroke: color-mix(in srgb, var(--spot-colour) 72%, var(--edge));
    stroke-width: 0.35;
    opacity: 0.92;
  }
  .surface-colours.spreading .surface-colour-streak {
    animation: milk-colour-streak 1050ms cubic-bezier(.12, .78, .18, 1) both;
  }
  .surface-colours.spreading .surface-colour-drop {
    animation: milk-colour-drop 1050ms cubic-bezier(.12, .78, .18, 1) both;
  }
  .milk-curds ellipse {
    transform-box: fill-box;
    transform-origin: center;
    stroke: color-mix(in srgb, var(--edge) 38%, transparent);
    stroke-width: 0.3;
    filter: drop-shadow(0 0.5px 0.5px color-mix(in srgb, var(--edge) 30%, transparent));
  }
  .milk-curds.forming ellipse {
    animation: curds-form 900ms cubic-bezier(.18, .78, .22, 1) both;
  }
  .milk-curds.forming ellipse:nth-child(3n) { animation-delay: 90ms; }
  .milk-curds.forming ellipse:nth-child(3n + 1) { animation-delay: 180ms; }
  .foam-overflow {
    --foam-spill-edge: color-mix(in srgb, var(--foam-colour) 68%, var(--ink));
    --foam-spill-light: color-mix(in srgb, white 54%, var(--foam-colour));
  }
  .foam-overflow ellipse, .foam-runoff {
    fill: var(--foam-spill-light);
    stroke: var(--foam-spill-edge);
    stroke-width: 0.6;
  }
  .foam-pool {
    transform-box: fill-box;
    transform-origin: center;
  }
  .flowing .foam-pool { animation: pool-spread 1.1s 1.76s ease-out both; }
  .foam-overflow .foam-spill-edge,
  .foam-overflow .foam-spill-flow {
    fill: none;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
  .foam-overflow .foam-spill-edge {
    stroke: var(--foam-spill-edge);
    stroke-width: var(--spill-width);
  }
  .foam-overflow .foam-spill-flow {
    stroke: var(--foam-spill-light);
    stroke-width: calc(var(--spill-width) - 0.9px);
  }
  .flowing .foam-spill-cap { animation: foam-spill-cap 340ms ease-out 850ms both; }
  .flowing .foam-spill-edge, .flowing .foam-spill-flow {
    stroke-dasharray: 1;
    animation: foam-spill-grow 850ms ease-out 920ms both;
  }
  .flowing .foam-runoff { animation: foam-runoff var(--run-duration) var(--run-delay) linear infinite backwards; }
  @keyframes foam-spill-cap { from { opacity: 0; } to { opacity: 1; } }
  @keyframes foam-spill-grow { from { stroke-dashoffset: 1; } to { stroke-dashoffset: 0; } }
  @keyframes foam-resize {
    from { transform: scaleY(var(--foam-start-scale)); }
    to { transform: scaleY(1); }
  }
  @keyframes foam-pop {
    0%, 100% { transform: scale(.74); opacity: .46; }
    55% { transform: scale(1.19); opacity: 1; }
    74% { transform: scale(1.11); opacity: .82; }
    78% { transform: scale(.61); opacity: .33; }
  }
  @keyframes foam-runoff {
    0%, 100% { opacity: 0; }
    15%, 79% { opacity: 1; }
  }
  @keyframes pool-spread {
    from { opacity: 0; transform: scale(.2); }
    to { opacity: 1; transform: scale(1); }
  }
  @keyframes curds-form {
    from { transform: translateY(-10px) scale(0.25); opacity: 0; }
    to { transform: translateY(0) scale(1); opacity: 1; }
  }
  @keyframes surface-spread {
    from { transform: scaleX(0.16); opacity: 0.72; }
    to { transform: scaleX(1); opacity: 1; }
  }
  @keyframes milk-colour-streak {
    from { stroke-dasharray: 0 100; opacity: 0.55; }
    to { stroke-dasharray: 100 0; opacity: 0.82; }
  }
  @keyframes milk-colour-drop {
    from { transform: translateX(calc(50px - var(--spot-x, 50px))) scale(.65); }
    to { transform: translateX(0) scale(1); }
  }
  @keyframes rise {
    from {
      transform: translateY(0);
      opacity: 0.9;
    }
    to {
      transform: translateY(calc(-1 * var(--rise, 60px)));
      opacity: 0;
    }
  }
  /* GUI-114. The contact patch where the glassware (or the appliance
     carrying it) meets the bench top. Soft, dark and anchored to the
     drawing's base: it is what makes the object read as standing on the
     counter rather than hanging in front of it. */
  .bench-footing {
    fill: color-mix(in srgb, var(--shadow) 62%, transparent);
    filter: blur(1.6px);
  }
  .flame .outer {
    fill: var(--hot);
    animation: flicker var(--flame-duration, 0.4s) ease-in-out infinite alternate;
    transform-origin: 50px 20px;
  }
  .flame .inner {
    fill: var(--warn);
    animation: flicker calc(var(--flame-duration, 0.4s) * 0.82) ease-in-out infinite alternate-reverse;
    transform-origin: 50px 18px;
  }
  @keyframes flicker {
    from {
      transform: scaleY(1) scaleX(1);
      opacity: 0.95;
    }
    to {
      transform: scaleY(1.18) scaleX(0.92);
      opacity: 0.75;
    }
  }
  .steam {
    fill: none;
    stroke: var(--dim);
    stroke-width: 1.4;
    stroke-linecap: round;
    opacity: 0;
    animation: waft 2.4s ease-out infinite;
  }
  @keyframes waft {
    0% {
      opacity: 0;
      transform: translateY(4px);
    }
    25% {
      opacity: var(--steam-opacity, 0.65);
    }
    100% {
      opacity: 0;
      transform: translateY(-14px);
    }
  }
  .frost path {
    stroke: var(--cool);
    stroke-width: 1;
    opacity: 0.8;
  }
  .condensation-drop {
    fill: color-mix(in srgb, var(--cool) 22%, var(--cloud));
    stroke: color-mix(in srgb, var(--cool) 64%, var(--ink));
    stroke-width: .4;
  }
  .condensation-glint { fill: var(--surface); }
  .dew-growing {
    transform-box: fill-box;
    transform-origin: center;
    animation: dew-form 1.12s var(--dew-delay) ease-out both;
  }
  .dew-run {
    fill: none;
    stroke: color-mix(in srgb, var(--cool) 42%, var(--cloud));
    stroke-linecap: round;
    animation: dew-runoff .9s var(--dew-delay) ease-in both;
  }
  .condensing-drop { animation: condensing-fall 1.65s var(--condense-delay) ease-in both; }
  @keyframes dew-form {
    from { opacity: 0; transform: scale(.2); }
    to { opacity: 1; transform: scale(1); }
  }
  @keyframes dew-runoff {
    from { opacity: 0; transform: none; }
    28% { opacity: .7; }
    to { opacity: 0; transform: translateY(var(--dew-travel)); }
  }
  @keyframes condensing-fall {
    0% { opacity: 0; transform: none; }
    30%, 78% { opacity: .9; }
    to { opacity: 0; transform: translateY(var(--condense-fall)); }
  }
  /* Steady, not flickering: a body at one temperature glows at one colour.
     No animation here keeps a red-hot crucible free of per-frame work. */
  .incandescence {
    mix-blend-mode: screen;
    filter: blur(1.8px);
  }
  .rolling-boil .boil-bubble {
    fill: color-mix(in srgb, var(--surface) 70%, transparent);
    stroke: color-mix(in srgb, var(--dim) 70%, transparent);
    stroke-width: 0.4;
    animation-name: rise;
    animation-timing-function: linear;
    animation-iteration-count: infinite;
  }
  .rolling-boil .boil-surface {
    fill: none;
    stroke: color-mix(in srgb, var(--surface) 62%, transparent);
    stroke-width: 1.1;
    stroke-linecap: round;
    animation: churn var(--churn, 0.7s) ease-in-out infinite alternate;
  }
  @keyframes churn {
    from { transform: translateY(-0.6px) scaleX(1); }
    to { transform: translateY(0.8px) scaleX(0.97); }
  }
  .falling {
    stroke: color-mix(in srgb, var(--ink) 45%, transparent);
    stroke-width: .44;
    transform-box: fill-box;
    transform-origin: center;
    animation: fall var(--drop-time) var(--drop-delay) ease-in both;
  }
  .gravity-settling text { fill: var(--ink); font: 700 5px system-ui, sans-serif; }
  .settling-readout { fill: color-mix(in srgb, var(--surface) 82%, transparent); stroke: var(--edge); stroke-width: .5; }
  .settling-grain, .resuspended-particle {
    stroke: color-mix(in srgb, var(--ink) 52%, transparent);
    stroke-width: .44;
  }
  .settling-grain { animation: gravity-settle var(--settle-duration) var(--settle-delay) linear both; }
  @keyframes gravity-settle {
    from { opacity: .9; transform: translate(0, 0); }
    78% { opacity: .85; }
    to { opacity: 0; transform: translate(var(--settle-drift), var(--settle-distance)); }
  }
  .stir-result rect { fill: color-mix(in srgb, var(--surface) 84%, transparent); stroke: var(--instrument); stroke-width: .5; }
  .stir-result text { fill: var(--ink); font: 700 4.5px system-ui, sans-serif; }
  .stir-result .rate-boundary { fill: var(--dim); font-size: 3.7px; }
  .resuspended-particle { animation: resuspend var(--resuspend-duration) var(--resuspend-delay) ease-out both; }
  @keyframes resuspend {
    0% { opacity: 0; transform: translate(0, 0); }
    16% { opacity: .9; }
    48% { transform: translate(var(--resuspend-turn), calc(-.5 * var(--resuspend-rise))); }
    76% { opacity: .88; }
    100% { opacity: 0; transform: translate(calc(-.52 * var(--resuspend-turn)), calc(-1 * var(--resuspend-rise))); }
  }
  /* GUI-099 ANIM-5. Every opacity, radius, count and offset below is set
     inline from an engine number; the rules here only say what the shape
     is made of and how it moves. */
  .absorb-bubble { fill: none; stroke: var(--instrument); stroke-width: .7; transform-box: fill-box; transform-origin: center; animation: absorb-sink 2.4s ease-in infinite; }
  @keyframes absorb-sink {
    from { transform: translateY(0) scale(1); opacity: .85; }
    to { transform: translateY(var(--sink, 20px)) scale(.15); opacity: 0; }
  }
  .microscope-control { position: absolute; z-index: 6; inset-block-start: .35rem; inset-inline-start: .35rem; }
  details.microscope-control { inset-inline-end: .35rem; pointer-events: none; }
  .microscope-icon {
    display: grid;
    place-items: center;
    width: 34px;
    height: 34px;
    padding: 0;
    border: 1px solid var(--edge);
    border-radius: 9px;
    background: var(--surface);
    color: var(--instrument);
    list-style: none;
    cursor: pointer;
    pointer-events: auto;
  }
  .microscope-icon:hover, .microscope-control[open] .microscope-icon { border-color: var(--instrument); }
  .microscope-icon::-webkit-details-marker { display: none; }
  .microscope-icon :global(svg) { margin: 0; width: 19px; height: 19px; }
  .microscope-options {
    margin-top: .2rem;
    max-height: 12rem;
    overflow-y: auto;
    padding: .2rem;
    border: 1px solid var(--edge);
    border-radius: 8px;
    background: var(--surface);
    box-shadow: 0 5px 14px var(--shadow);
    pointer-events: auto;
    touch-action: pan-y;
  }
  .microscope-options button {
    width: 100%;
    min-height: 32px;
    padding: .25rem .4rem;
    border: 0;
    border-radius: 5px;
    color: var(--ink);
    background: transparent;
    font: inherit;
    font-size: .73rem;
    text-align: start;
    overflow-wrap: anywhere;
    cursor: pointer;
  }
  .microscope-options button:hover, .microscope-options button:focus-visible { background: var(--surface-raised); }
  .saturation-haze { fill: var(--cloud); pointer-events: none; }
  .supersaturation .saturation-readout { fill: color-mix(in srgb, var(--surface) 82%, transparent); stroke: var(--edge); stroke-width: .5; }
  .supersaturation text { fill: var(--ink); font: 700 5px system-ui, sans-serif; }
  .partition-band { fill: var(--instrument); pointer-events: none; }
  .partition-arrow { fill: none; stroke: var(--instrument); stroke-width: 1; stroke-linecap: round; stroke-linejoin: round; animation: partition-drift 1.6s ease-in-out infinite; }
  @keyframes partition-drift { 0%, 100% { opacity: .3; } 50% { opacity: .95; } }
  .headspace-settled rect { fill: color-mix(in srgb, var(--surface) 84%, transparent); stroke: var(--instrument); stroke-width: .5; }
  .headspace-settled text { fill: var(--ink); font: 700 4.2px system-ui, sans-serif; }
  /* transform-box, or the scale below happens about the viewBox origin and
     the spots slide across the vessel instead of growing where they are. */
  .corrosion-bloom circle { fill: #a84f28; stroke: #71341d; stroke-width: .35; pointer-events: none; transform-box: fill-box; transform-origin: center; animation: corrosion-bloom-in .8s ease-out both; }
  @keyframes corrosion-bloom-in { from { transform: scale(.2); } to { transform: scale(1); } }
  /* GUI-099 ANIM-6. Radius, opacity, arc length, stroke width, count and
     tempo are all set inline from an engine number; these rules only say
     what the shapes are made of. */
  .reaction-front { fill: none; stroke: var(--instrument); stroke-width: .9; stroke-dasharray: 3 2.5; transform-box: fill-box; transform-origin: center; animation: reaction-pulse 2s ease-in-out infinite; }
  @keyframes reaction-pulse { 0%, 100% { opacity: .25; transform: scale(.9); } 50% { opacity: .85; transform: scale(1.05); } }
  .reaction-readout, .adsorb-readout, .shear-readout { fill: color-mix(in srgb, var(--surface) 84%, transparent); stroke: var(--instrument); stroke-width: .5; }
  .reacting text, .adsorbing text, .thickening text { fill: var(--ink); font: 700 4.2px system-ui, sans-serif; }
  .reacting .reaction-catalyst, .adsorbing .adsorb-remainder { fill: var(--dim); font-size: 3.7px; }
  .exotherm-halo { fill: none; stroke: var(--hot); stroke-width: 4; filter: blur(2px); pointer-events: none; }
  .neutralise-mark { fill: none; stroke: var(--instrument); stroke-width: .9; stroke-linecap: round; animation: neutralise-cancel 1.4s ease-out infinite; }
  @keyframes neutralise-cancel { from { opacity: .95; } to { opacity: 0; } }
  .rider { transform-box: fill-box; transform-origin: center; animation: bubble-ride-cycle 4s ease-in-out infinite; }
  @keyframes bubble-ride-cycle {
    0%, 15% { transform: translateY(0); }
    50% { transform: translateY(calc(-1 * var(--ride-rise, 20px))); }
    85%, 100% { transform: translateY(0); }
  }
  .rider-body { fill: color-mix(in srgb, #5a3a2a 76%, var(--surface)); stroke: var(--edge-strong); stroke-width: .4; }
  .rider-bubble { fill: none; stroke: var(--dim); stroke-width: .5; }
  .sorbent-bed { fill: #241f1c; pointer-events: none; }
  .shear-arc { fill: none; stroke: var(--instrument); stroke-linecap: round; }
  /* GUI-099 ANIM-7. Widths, counts, opacities and radii are set inline
     from engine numbers; these rules give the shapes their material. */
  .partition-dot { fill: var(--instrument); opacity: .75; }
  .partition-dot.upper { fill: var(--cloud); opacity: .85; }
  .osmotic-body { fill: color-mix(in srgb, #e8d9a8 72%, var(--surface)); stroke: var(--edge-strong); stroke-width: .6; }
  .osmotic-arrow { fill: none; stroke: var(--instrument); stroke-width: 1.1; stroke-linecap: round; animation: osmotic-flow 1.8s ease-in-out infinite; }
  @keyframes osmotic-flow { 0%, 100% { opacity: .2; } 50% { opacity: .9; } }
  .guttering-flame { fill: none; stroke: #ff8c00; stroke-width: 1.6; stroke-linecap: round; animation: gutter-out 1.6s ease-in-out infinite; }
  @keyframes gutter-out { 0%, 100% { transform: scaleY(1); } 50% { transform: scaleY(.55); } }
  .starve-readout, .thermal-equilibrium rect { fill: color-mix(in srgb, var(--surface) 84%, transparent); stroke: var(--instrument); stroke-width: .5; }
  .flame-starved text, .autoignition-gap text, .thermal-equilibrium text { fill: var(--ink); font: 700 4.2px system-ui, sans-serif; }
  .thermal-equilibrium.detached rect { stroke: var(--dim); stroke-dasharray: 2 1.5; }
  .thermal-equilibrium .equilibrium-boundary { fill: var(--dim); font-size: 3.5px; }
  .gap-track { fill: color-mix(in srgb, var(--surface) 70%, transparent); stroke: var(--edge); stroke-width: .4; }
  /* Smoke, not flame: grey, thin, and never as bright as the guttering
     flame above it, because nothing here is burning. */
  .unlit-wisp { fill: none; stroke: var(--dim); stroke-linecap: round; animation: wisp-rise 3.4s ease-in-out infinite; }
  @keyframes wisp-rise { 0%, 100% { transform: translateY(0); } 50% { transform: translateY(-1.5px); } }
  .gap-fill { fill: var(--danger); opacity: .7; }
  .decay-tick { stroke: var(--instrument); stroke-width: .8; stroke-linecap: round; animation: decay-flash 1.1s ease-out infinite; }
  @keyframes decay-flash { from { opacity: .95; } to { opacity: 0; } }
  /* GUI-099 ANIM-8. Widths, radii, counts, opacities and periods all come
     from engine numbers set inline. */
  .consumed-ribbon { fill: color-mix(in srgb, #b8bfc4 78%, var(--surface)); stroke: var(--edge-strong); stroke-width: .4; }
  .consuming.remainder-unknown .consumed-ribbon { stroke-dasharray: 2 1.5; }
  .consumed-edge { fill: none; stroke: var(--dim); stroke-width: .5; animation: consume-nibble 1.3s ease-out infinite; }
  @keyframes consume-nibble { from { opacity: .9; transform: translateX(0); } to { opacity: 0; transform: translateX(4px); } }
  .powder-grain { fill: var(--cloud); stroke: color-mix(in srgb, var(--edge-strong) 55%, transparent); stroke-width: .25; }
  .substrate-haze { fill: color-mix(in srgb, white 82%, var(--cloud)); pointer-events: none; }
  .sweep.swept-live line, .sweep.swept-live path { animation: sweep-drift var(--sweep-period, 2s) linear infinite; }
  @keyframes sweep-drift { 0% { opacity: .25; } 50% { opacity: 1; } 100% { opacity: .25; } }
  /* GUI-099 ANIM-9. Both keyframe endpoints of the gel front are engine
     heights, set inline; the warmth of each mix band is an engine
     temperature on one shared ramp. */
  .gel-front { stroke: color-mix(in srgb, var(--instrument) 70%, white); stroke-width: 1.4; stroke-linecap: round; animation: gel-set-sweep 1.8s ease-in-out infinite; }
  @keyframes gel-set-sweep {
    from { transform: translateY(var(--gel-from-y)); opacity: .95; }
    to { transform: translateY(var(--gel-to-y)); opacity: .3; }
  }
  .mix-band { fill: color-mix(in srgb, #e2503c calc(var(--warmth) * 100%), #4a8fd0); stroke: var(--edge); stroke-width: .4; opacity: .8; }
  .mix-band.settled { stroke: var(--ink); stroke-width: .7; opacity: 1; }
  .mix-thermal.outside-pair .mix-band.settled { stroke: var(--danger); stroke-dasharray: 2 1; }
  .mix-thermal text { fill: var(--ink); font: 700 4.2px system-ui, sans-serif; }
  .hydration-drop { fill: none; stroke: var(--cloud); stroke-width: .7; animation: hydration-out 2.2s ease-in infinite; }
  .hydration:not(.driving-off) .hydration-drop { animation-name: hydration-in; }
  @keyframes hydration-out {
    from { transform: translateY(0); opacity: .9; }
    to { transform: translateY(calc(-1 * var(--water-travel, 14px))); opacity: 0; }
  }
  @keyframes hydration-in {
    from { transform: translateY(calc(-1 * var(--water-travel, 14px))); opacity: 0; }
    to { transform: translateY(0); opacity: .9; }
  }
  @keyframes fall {
    0% { opacity: 0; transform: scale(.3); }
    24% { opacity: .95; transform: scale(1); }
    80% { opacity: .9; }
    100% { opacity: .24; transform: translate(var(--drift), var(--fall)) scale(.9); }
  }
  .dissolving {
    stroke: var(--ink);
    stroke-opacity: .55;
    stroke-width: .4;
    transform-box: fill-box;
    transform-origin: center;
    animation: dissolve var(--dissolve-time) ease-out var(--dissolve-delay) both;
  }
  @keyframes dissolve {
    from {
      opacity: 0.85;
      transform: scale(1);
    }
    to {
      opacity: 0;
      transform: translateX(var(--dissolve-drift)) scale(0.06);
    }
  }
  .scene-liquid-layer {
    transition: fill .55s ease-out, opacity .55s ease-out;
  }
  .temperature-motion { --thermal-ink: var(--cool); pointer-events: none; }
  .phase-covered { opacity: 0; }
  .solid-phase-motion {
    pointer-events: none;
    transform-origin: 0 0;
    animation: solid-phase-height 1.65s cubic-bezier(.36,.1,.3,1) both;
  }
  .phase-facet {
    fill: color-mix(in srgb, var(--phase-colour) 45%, var(--surface));
    stroke: color-mix(in srgb, var(--phase-colour) 52%, var(--edge-strong));
    stroke-width: .6;
    animation: phase-facets 2.45s ease-out both;
  }
  @keyframes solid-phase-height {
    from { transform: translateY(var(--phase-start-y)) scaleY(var(--phase-start-scale)); }
    to { transform: translateY(var(--phase-end-y)) scaleY(var(--phase-end-scale)); }
  }
  @keyframes phase-facets {
    0% { opacity: 0; }
    32%, 54% { opacity: .8; }
    100% { opacity: 0; }
  }
  .temperature-motion.warming { --thermal-ink: var(--hot); }
  .temperature-band, .temperature-direction {
    fill: none;
    stroke: var(--thermal-ink);
    stroke-linecap: round;
    stroke-linejoin: round;
  }
  .temperature-band {
    stroke-width: 1.8;
    animation: temperature-sweep 1.28s var(--thermal-delay) ease-out both;
  }
  .temperature-direction {
    stroke-width: 1.6;
    filter: drop-shadow(0 0 1px var(--surface));
  }
  @keyframes temperature-sweep {
    from { opacity: 0; transform: translateY(0); }
    28%, 65% { opacity: var(--thermal-strength); }
    to { opacity: 0; transform: translateY(var(--thermal-travel)); }
  }
  @media (prefers-reduced-motion: reduce) {
    .scene-liquid-layer { transition: none; }
    .temperature-band, .solid-phase-motion { display: none; }
    .phase-covered { opacity: 1; }
  }
  .headspace {
    fill: var(--cool);
    pointer-events: none;
  }
  .emulsion-drop {
    fill: color-mix(in srgb, var(--surface) 55%, transparent);
    stroke: color-mix(in srgb, var(--edge-strong) 40%, transparent);
    stroke-width: 0.3;
  }
  .transferred-oil-drop {
    fill: color-mix(in srgb, var(--emulsion-colour) 68%, var(--cloud));
    stroke: color-mix(in srgb, var(--emulsion-colour) 48%, var(--edge-strong));
    stroke-width: .5;
  }
  .ferment-bubble {
    fill: none;
    stroke: var(--dim);
    stroke-width: 0.7;
    animation-name: rise;
    animation-timing-function: linear;
    animation-iteration-count: infinite;
  }
  .uv-beam .uv-in,
  .uv-beam .uv-out {
    opacity: 0.85;
  }
  .uv-readout {
    fill: var(--ink);
    font: 700 5px system-ui, sans-serif;
  }
  .piston-assembly .lid {
    transition: y 0.45s cubic-bezier(0.3, 0.7, 0.35, 1);
  }
  .piston-assembly .piston {
    transition: y1 0.45s cubic-bezier(0.3, 0.7, 0.35, 1), y2 0.45s cubic-bezier(0.3, 0.7, 0.35, 1);
  }
  .shimmer {
    fill: var(--cloud);
    opacity: 0;
    animation: shimmer 1.8s ease-in-out;
  }
  @keyframes shimmer {
    0%,
    100% {
      opacity: 0;
    }
    50% {
      opacity: 0.35;
    }
  }
  .instrument {
    opacity: 0;
    animation: instrument-in 0.4s ease-out forwards;
  }
  @keyframes instrument-in {
    from { opacity: 0; transform: translateY(-6px); }
    to { opacity: 1; transform: translateY(0); }
  }
  .stand {
    stroke: var(--edge-strong);
    stroke-width: 1.4;
  }
  .stand-base {
    stroke: var(--edge-strong);
    stroke-width: 2;
  }
  .clamp {
    stroke: var(--edge-strong);
    stroke-width: 1.6;
  }
  .burette-col {
    fill: none;
    stroke: var(--edge-strong);
    stroke-width: 0.8;
  }
  .burette-fill {
    fill: var(--cool);
    opacity: 0.55;
    transition: y 0.4s ease, height 0.4s ease;
  }
  .burette-tap {
    fill: var(--edge-strong);
  }
  .burette-tip {
    fill: var(--edge-strong);
  }
  .burette-tube {
    stroke: var(--dim);
    stroke-width: 0.6;
    stroke-dasharray: 2 2;
    opacity: 0.5;
  }
  .burette-drop {
    fill: var(--cool);
    animation: drip-fall 0.8s ease-in infinite;
  }
  .therm-stem {
    fill: var(--edge-strong);
    opacity: 0.8;
  }
  .therm-bulb {
    fill: var(--hot, #c44);
    stroke: var(--edge-strong);
    stroke-width: 0.6;
  }
  .therm-mercury {
    fill: var(--hot, #c44);
    opacity: 0.7;
  }
  .probe-stem {
    fill: var(--dim);
    opacity: 0.8;
  }
  .probe-tip {
    fill: var(--cloud);
    stroke: var(--dim);
    stroke-width: 0.6;
  }
  .probe-wire {
    fill: none;
    stroke: var(--dim);
    stroke-width: 0.8;
  }
  .meter-body {
    fill: color-mix(in srgb, var(--instrument) 34%, var(--surface));
    stroke: var(--edge-strong);
    stroke-width: 0.8;
    filter: drop-shadow(0 1px 1px var(--shadow));
  }
  .thermometer-meter { fill: color-mix(in srgb, var(--hot) 20%, var(--surface)); }
  .ph-meter { fill: color-mix(in srgb, var(--discovery) 22%, var(--surface)); }
  .meter-screen {
    fill: color-mix(in srgb, var(--success) 18%, var(--ink));
    stroke: var(--edge-strong);
    stroke-width: 0.45;
  }
  .meter-value,
  .meter-unit {
    fill: var(--surface);
    font-family: ui-monospace, SFMono-Regular, Menlo, monospace;
    font-weight: 800;
    pointer-events: none;
  }
  .meter-value { font-size: 4.5px; }
  .meter-unit { fill: var(--ink); font-size: 3.5px; }
  .balance-inst { opacity: 1; transform-origin: 50px 132px; animation: balance-settle .38s ease-out forwards; }
  .balance-pan { fill: color-mix(in srgb, var(--surface) 72%, var(--edge)); stroke: var(--edge-strong); stroke-width: .7; }
  .balance-neck { fill: color-mix(in srgb, var(--instrument) 16%, var(--surface)); stroke: var(--edge-strong); stroke-width: .7; }
  .balance-body { fill: color-mix(in srgb, var(--instrument) 28%, var(--surface)); stroke: var(--edge-strong); stroke-width: .8; }
  .balance-screen { fill: color-mix(in srgb, var(--success) 18%, var(--ink)); stroke: var(--edge-strong); stroke-width: .4; }
  .balance-value { fill: var(--surface); font-family: ui-monospace, SFMono-Regular, Menlo, monospace; font-size: 3.1px; font-weight: 850; }
  .balance-key { fill: var(--primary); }
  @keyframes balance-settle { 0% { transform: translateY(3px) scaleY(.96); } 55% { transform: translateY(-1px) scaleY(1.01); } 100% { transform: none; } }
  .pressure-inst { transform-origin: 79px 20px; }
  .gauge-hose { fill: none; stroke: var(--edge-strong); stroke-width: 2; stroke-linecap: round; }
  .gauge-case { fill: var(--surface); stroke: var(--edge-strong); stroke-width: 2; filter: drop-shadow(0 1px 1px var(--shadow)); }
  .gauge-safe, .gauge-warning { fill: none; stroke-width: 2.2; stroke-linecap: round; }
  .gauge-safe { stroke: var(--success); }
  .gauge-warning { stroke: var(--bad); }
  .gauge-tick { stroke: var(--dim); stroke-width: .7; }
  .gauge-needle { stroke: var(--hot); stroke-width: 1.5; stroke-linecap: round; transition: transform .45s cubic-bezier(.2,.8,.2,1); }
  .gauge-pin { fill: var(--hot); stroke: var(--surface); stroke-width: .7; }
  .gauge-readout { fill: color-mix(in srgb, var(--success) 18%, var(--ink)); }
  .gauge-value { fill: var(--surface); font-family: ui-monospace, SFMono-Regular, Menlo, monospace; font-size: 3.8px; font-weight: 850; }
  .gauge-unit { fill: var(--ink); font-size: 3px; font-weight: 800; }
  .volume-inst { transform-origin: 67px 24px; }
  .syringe-hose { fill: none; stroke: var(--ink); stroke-width: 1.8; stroke-linecap: round; }
  .syringe-barrel { fill: var(--surface-raised); stroke: var(--ink); stroke-width: 1.5; }
  .syringe-gas { fill: color-mix(in srgb, var(--cool) 38%, var(--surface)); transition: x .45s ease, width .45s ease; }
  .syringe-piston, .syringe-rod, .syringe-handle, .syringe-flange { stroke: var(--instrument); stroke-width: 2; stroke-linecap: round; transition: x1 .45s ease, x2 .45s ease; }
  .syringe-tick { stroke: var(--ink); stroke-width: .8; }
  .syringe-screen, .conductivity-screen { fill: color-mix(in srgb, var(--success) 18%, var(--ink)); }
  .syringe-value, .conductivity-value { fill: var(--surface); font-family: ui-monospace, SFMono-Regular, Menlo, monospace; font-size: 3.5px; font-weight: 850; }
  .syringe-value { font-size: 5px; }
  .conductivity-meter { fill: color-mix(in srgb, var(--cool) 24%, var(--surface)); stroke: var(--edge-strong); stroke-width: .8; filter: drop-shadow(0 1px 1px var(--shadow)); }
  .conductivity-unit { fill: var(--ink); font-size: 3px; font-weight: 800; }
  .conductivity-wire { fill: none; stroke: var(--dim); stroke-width: 1; }
  .conductivity-probe { fill: var(--cool); fill-opacity: var(--conductivity-opacity); stroke: var(--edge-strong); stroke-width: .7; }
  .conductivity-electrode { stroke: var(--action); stroke-width: 1; opacity: calc(.35 + var(--conductivity) * .65); }
  .calorimeter-jacket { fill: color-mix(in srgb, var(--cool) 12%, var(--surface)); fill-opacity: .88; stroke: var(--instrument); stroke-width: 2.2; }
  .calorimeter-lid { fill: none; stroke: var(--instrument); stroke-width: 2.2; stroke-linecap: round; }
  .calorimeter-screen, .uvvis-screen { fill: color-mix(in srgb, var(--success) 18%, var(--ink)); stroke: var(--edge-strong); stroke-width: .45; }
  .calorimeter-value, .uvvis-value { fill: var(--surface); font-family: ui-monospace, SFMono-Regular, Menlo, monospace; font-size: 3.7px; font-weight: 850; }
  .uvvis-body { fill: color-mix(in srgb, var(--discovery) 20%, var(--surface)); stroke: var(--edge-strong); stroke-width: 1; filter: drop-shadow(0 1px 1px var(--shadow)); }
  .uvvis-lid { fill: color-mix(in srgb, var(--discovery) 12%, var(--surface)); stroke: var(--edge-strong); stroke-width: 1; }
  .uvvis-cuvette { fill: color-mix(in srgb, var(--glass) 72%, transparent); stroke: var(--edge-strong); stroke-width: .7; }
  .uvvis-beam { stroke: var(--beam); stroke-width: 2; stroke-linecap: round; }
  .uvvis-beam.output { opacity: var(--transmittance); }
  .uvvis-wavelength { fill: var(--ink); font-size: 3px; font-weight: 800; }
  .chromatograph-inst { transform-origin: 11px 51px; }
  .chromatograph-body { fill: color-mix(in srgb, var(--discovery) 14%, var(--surface)); stroke: var(--edge-strong); stroke-width: 1; filter: drop-shadow(0 1px 1px var(--shadow)); }
  .chromatograph-column { fill: color-mix(in srgb, var(--glass) 72%, transparent); stroke: var(--instrument); stroke-width: .8; }
  .chromatograph-solvent { fill: color-mix(in srgb, var(--cool) 28%, var(--surface)); stroke: var(--edge-strong); stroke-width: .6; }
  .chromatograph-tube, .chromatograph-flow { fill: none; stroke: var(--instrument); stroke-width: 1.1; stroke-linecap: round; }
  .chromatograph-flow { stroke-dasharray: 2 2; opacity: .55; animation: column-flow .6s linear infinite; }
  .chromatograph-band { opacity: var(--band-opacity); transform-origin: center; animation: band-elute 2.8s cubic-bezier(.22,.7,.25,1) var(--band-delay) both; }
  .chromatograph-band.band-0 { fill: var(--action); }
  .chromatograph-band.band-1 { fill: var(--hot); }
  .chromatograph-band.band-2 { fill: var(--cool); }
  .chromatograph-band.band-3 { fill: var(--success); }
  .chromatograph-band.band-4 { fill: var(--discovery); }
  .chromatograph-screen { fill: color-mix(in srgb, var(--success) 18%, var(--ink)); stroke: var(--edge-strong); stroke-width: .45; }
  .chromatograph-count { fill: var(--surface); font-size: 3.2px; font-weight: 850; }
  .chromatograph-plates { fill: var(--surface); font-size: 2.7px; font-weight: 700; opacity: .82; }
  @keyframes column-flow { to { stroke-dashoffset: -4; } }
  @keyframes band-elute { from { transform: translateY(calc(-1 * var(--band-travel))); opacity: .16; } to { transform: translateY(0); opacity: var(--band-opacity); } }
  .inspection-field { fill: color-mix(in srgb, var(--surface) 88%, var(--cool)); }
  .inspection-liquid { opacity: .72; }
  .inspection-meniscus { fill: none; stroke: color-mix(in srgb, var(--surface) 72%, var(--cool)); stroke-width: 1.2; }
  .inspection-speck { fill: var(--edge-strong); }
  .inspection-deposit { stroke: var(--edge-strong); stroke-width: .45; }
  .inspection-bubble { fill: none; stroke: var(--surface); stroke-width: .8; animation: inspection-rise 1.35s ease-out infinite; }
  .magnifier-rim { fill: none; stroke: var(--instrument); stroke-width: 3; filter: drop-shadow(0 2px 2px var(--shadow)); }
  .magnifier-handle { fill: none; stroke: var(--instrument); stroke-width: 6; stroke-linecap: round; filter: drop-shadow(0 2px 2px var(--shadow)); }
  @keyframes inspection-rise { to { opacity: 0; transform: translateY(-10px); } }
  .geiger-body { fill: color-mix(in srgb, var(--hot) 22%, var(--surface)); stroke: var(--edge-strong); stroke-width: 1; filter: drop-shadow(0 1px 1px var(--shadow)); }
  .geiger-screen { fill: color-mix(in srgb, var(--success) 18%, var(--ink)); stroke: var(--edge-strong); stroke-width: .45; }
  .geiger-value { fill: var(--surface); font-family: ui-monospace, SFMono-Regular, Menlo, monospace; font-size: 4px; font-weight: 850; }
  .geiger-unit { fill: var(--ink); font-size: 3.2px; font-weight: 850; }
  .geiger-led { fill: var(--danger); animation: geiger-flash var(--count-cadence) step-end infinite; }
  .geiger-wire { fill: none; stroke: var(--edge-strong); stroke-width: 1.2; }
  .geiger-probe { fill: var(--instrument); stroke: var(--edge-strong); stroke-width: 1; }
  .geiger-pulse { fill: none; stroke: var(--danger); stroke-width: .8; transform-origin: 45px 76px; animation: geiger-count var(--count-cadence) ease-out infinite; }
  @keyframes geiger-flash { 0%, 18% { opacity: 1; } 19%, 100% { opacity: .18; } }
  @keyframes geiger-count { from { opacity: .75; transform: scale(.35); } to { opacity: 0; transform: scale(1.3); } }
  .burner-foot { fill: var(--shadow); opacity: .38; }
  .burner-base, .burner-barrel, .burner-collar { fill: color-mix(in srgb, var(--instrument) 34%, var(--edge-strong)); stroke: var(--edge-strong); stroke-width: .8; }
  .burner-hose, .wire-handle, .wire-loop { fill: none; stroke: var(--edge-strong); stroke-width: 1.5; stroke-linecap: round; }
  .wire-loop { stroke-width: 1; }
  .test-flame { stroke: var(--edge-strong); stroke-width: .45; transform-origin: 18px 99px; animation: test-flame var(--test-flame-rate) ease-in-out infinite alternate; }
  .test-flame-core { fill: color-mix(in srgb, var(--surface) 72%, var(--cool)); opacity: .78; }
  @keyframes test-flame { to { transform: scaleX(.82) scaleY(1.08) rotate(1.5deg); } }
  .gas-test-rig { filter: drop-shadow(0 2px 2px var(--shadow)); }
  .test-stick, .forceps, .delivery-tube, .gas-test-tube { fill: none; stroke: var(--edge-strong); stroke-width: 2; stroke-linecap: round; stroke-linejoin: round; }
  .test-stick { stroke: #8b5a32; stroke-width: 3; }
  .test-flame-small, .relit-flame { fill: var(--hot); stroke: var(--danger); stroke-width: .6; animation: gas-flame .38s ease-in-out infinite alternate; transform-origin: center; }
  .ember { fill: #ff6538; stroke: #6e2b14; stroke-width: .6; }
  .pop-wave { fill: none; stroke: var(--hot); stroke-width: 2; animation: pop-wave .72s ease-out infinite; transform-origin: 54px 17px; }
  .result-word { fill: var(--danger); font: 900 7px system-ui, sans-serif; paint-order: stroke; stroke: var(--surface); stroke-width: 2px; }
  .gas-test-tube { stroke: color-mix(in srgb, var(--cool) 72%, var(--edge-strong)); }
  .limewater-fill { fill: color-mix(in srgb, var(--cool) 10%, var(--surface)); stroke: var(--cool); stroke-width: .7; }
  .limewater-fill.milky { fill: color-mix(in srgb, var(--surface) 86%, var(--cloud)); }
  .lime-particle { fill: var(--cloud); stroke: var(--edge); stroke-width: .35; animation: lime-cloud .7s ease-out both; }
  .litmus-strip { fill: #e85b70; stroke: var(--edge-strong); stroke-width: .6; transition: fill .45s ease; }
  .litmus-strip.changed { fill: #386fe5; }
  .water-drop { fill: var(--cool); opacity: .75; }
  .gas-test-result rect { fill: color-mix(in srgb, var(--surface) 88%, transparent); stroke: var(--edge); stroke-width: .6; }
  .gas-test-result circle { fill: var(--dim); }
  .gas-test-rig.positive .gas-test-result circle { fill: var(--success); }
  .gas-test-result text { fill: var(--ink); font: 800 5px system-ui, sans-serif; }
  @keyframes gas-flame { to { transform: scaleX(.78) scaleY(1.12) rotate(2deg); } }
  @keyframes pop-wave { from { opacity: .9; transform: scale(.35); } to { opacity: 0; transform: scale(1.8); } }
  @keyframes lime-cloud { from { opacity: 0; transform: translateY(6px); } to { opacity: .9; transform: translateY(0); } }
  .waft-hand { fill: color-mix(in srgb, #d79b73 74%, var(--surface)); stroke: var(--edge-strong); stroke-width: 1.1; stroke-linejoin: round; }
  .waft-current { fill: none; stroke: var(--instrument); stroke-width: 1.4; stroke-linecap: round; stroke-dasharray: 4 3; opacity: 0; animation: safe-waft 1.25s ease-out infinite; animation-delay: var(--waft-delay); }
  .waft-result rect { fill: color-mix(in srgb, var(--surface) 90%, transparent); stroke: var(--instrument); stroke-width: .6; }
  .waft-result text { fill: var(--ink); font: 750 4px system-ui, sans-serif; }
  .waft-result .waft-rule { fill: var(--danger); font-size: 3.5px; font-weight: 850; }
  .waft-result .waft-note { fill: var(--instrument); }
  @keyframes safe-waft { 0% { opacity: 0; stroke-dashoffset: 8; } 25% { opacity: var(--waft-strength); } 100% { opacity: 0; stroke-dashoffset: -8; } }
  @media (prefers-reduced-motion: reduce) {
    .instrument {
      animation: none;
      opacity: 1;
    }
    /* The readout still appears and still stays its full six seconds; it
       just stops sliding in. Duration is information, not motion. */
    .instrument-readout { animation: none; }
    .balance-inst { animation: none; }
    .gauge-needle { transition: none; }
    .syringe-gas, .syringe-piston, .syringe-rod, .syringe-handle { transition: none; }
    .chromatograph-flow, .chromatograph-band { animation: none; }
    .inspection-bubble { animation: none; }
    .geiger-led, .geiger-pulse { animation: none; }
    .test-flame { animation: none; }
    .test-flame-small, .relit-flame, .pop-wave, .lime-particle { animation: none; }
    .waft-current { animation: none; opacity: .55; }
    /* The evidence stays — every data-* attribute and every readout is
       still rendered at its engine value; only the movement stops. */
    .absorb-bubble { animation: none; opacity: .7; }
    .partition-arrow { animation: none; opacity: .8; }
    .unlit-wisp { animation: none; }
    .corrosion-bloom circle { animation: none; }
    .reaction-front { animation: none; opacity: .6; }
    .neutralise-mark { animation: none; opacity: .8; }
    .rider { animation: none; }
    .osmotic-arrow { animation: none; opacity: .8; }
    .guttering-flame { animation: none; }
    .decay-tick { animation: none; opacity: .8; }
    .consumed-edge { animation: none; opacity: .7; }
    .sweep.swept-live line, .sweep.swept-live path { animation: none; opacity: 1; }
    .gel-front { animation: none; transform: translateY(var(--gel-to-y)); }
    .hydration-drop { animation: none; opacity: .75; }
    .burette-fill,
    .piston-assembly .lid,
    .piston-assembly .piston {
      transition: none;
    }
    .bubble,
    .electrode-bubble,
    .ferment-bubble,
    .boil-bubble,
    .boil-surface,
    .foam-state.changing,
    .flowing .foam-spill-cap,
    .flowing .foam-pool,
    .flowing .foam-spill-edge,
    .flowing .foam-spill-flow,
    .flowing .foam-runoff,
    .milk-curds.forming ellipse,
    .surface-colours.spreading .surface-colour-streak,
    .surface-colours.spreading .surface-colour-drop,
    .flame .outer,
    .flame .inner,
    .steam,
    .falling,
    .swirl,
    .dissolving,
    .shimmer,
    .stirrer,
    .heat-wave,
    .burst path,
    .burst circle,
    .foam-state.changing .foam-cell,
    .polymer-strand.chain,
    .vessel.bursting {
      animation: none;
    }
    .steam {
      opacity: 0.4;
    }
    .dew-growing, .condensing-drop { animation: none; }
    .dew-run { display: none; }
    .foam-runoff { display: none; }
    .settling-grain, .resuspended-particle { display: none; }
  }
  .caption {
    position: relative;
    min-inline-size: 0;
    inline-size: 100%;
    overflow-wrap: anywhere;
    display: flex;
    flex-wrap: wrap;
    gap: 0.3rem;
    justify-content: center;
    font-size: 0.78rem;
  }
  .observation-status {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip-path: inset(50%);
    white-space: nowrap;
  }
  /* A plate of its own. The name used to be dim ink straight on the counter,
     and the counter is whatever colour the room is: 1.3:1 to 3:1 measured. */
  .label {
    padding: 0.02rem 0.42rem;
    border-radius: 999px;
    color: var(--ink);
    background: color-mix(in srgb, var(--surface) 88%, transparent);
  }
  .apparatus-status {
    width: 100%;
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 0.28rem;
    padding: 0.18rem 0.42rem;
    border: 1px solid color-mix(in srgb, var(--instrument) 35%, var(--edge));
    border-radius: 999px;
    color: var(--instrument);
    background: color-mix(in srgb, var(--instrument) 8%, var(--surface));
    font-size: 0.57rem;
    line-height: 1;
    white-space: nowrap;
  }
  .apparatus-status small { color: var(--dim); font-size: 0.52rem; }
  .status-light {
    width: 0.42rem;
    height: 0.42rem;
    border: 1px solid currentColor;
    border-radius: 50%;
    background: var(--surface);
  }
  .apparatus-status.running {
    color: var(--success);
    border-color: color-mix(in srgb, var(--success) 45%, var(--edge));
    background: color-mix(in srgb, var(--success) 9%, var(--surface));
  }
  .apparatus-status.running .status-light {
    background: var(--success);
    box-shadow: 0 0 0 3px color-mix(in srgb, var(--success) 16%, transparent);
    animation: status-pulse 0.8s ease-in-out infinite alternate;
  }
  @keyframes status-pulse { to { box-shadow: 0 0 0 6px transparent; } }
  .persistent-readout {
    width: 100%;
    /* No wider than the glass: neighbours carry the same plates. */
    max-width: 7.6rem;
    display: flex;
    flex-wrap: wrap;
    row-gap: 0;
    align-items: center;
    justify-content: center;
    gap: .35rem;
    padding: .2rem .45rem;
    border: 1px solid color-mix(in srgb, var(--discovery) 38%, var(--edge));
    border-radius: 8px;
    color: var(--discovery);
    background: color-mix(in srgb, var(--discovery) 7%, var(--surface));
  }
  .corrosion-readout {
    color: #9a4827;
    border-color: color-mix(in srgb, #a84f28 42%, var(--edge));
    background: color-mix(in srgb, #a84f28 7%, var(--surface));
  }
  .adsorption-readout {
    flex-wrap: wrap;
    color: #755017;
    border-color: color-mix(in srgb, #b67b20 45%, var(--edge));
    background: color-mix(in srgb, #b67b20 7%, var(--surface));
  }
  .adsorption-readout span,
  .adsorption-readout em {
    font-size: .72rem;
  }
  .partition-readout {
    flex-wrap: wrap;
  }
  .partition-readout span {
    font-size: .72rem;
  }
  .electrode-authority-readout {
    border-color: color-mix(in srgb, var(--instrument) 60%, var(--edge));
  }
  .electrode-authority-readout span,
  .electrode-authority-readout em {
    display: block;
  }
  /* Sized in px, not em: this is the one place on the bench where the
     number must survive a 64px-wide vessel on a 390px phone, and an em
     there is whatever the caption's 0.78rem happens to be. 24px of glyph
     and 15px of value are the floor VesselInstrumentReadout.test.ts holds
     this to. */
  .instrument-readout {
    /* Out of the flow: the vessel is centred on its spot, and a reading that
       took up room lifted the glass it had just measured. */
    position: absolute;
    z-index: 2;
    top: calc(100% + .3rem);
    left: 50%;
    translate: -50% 0;
    width: max-content;
    /* Bounded and wrappable: the vessel is absolutely placed on the stage,
       so a badge wider than the glass is free to be — but "1.280,0 µS/cm"
       should wrap inside the chip rather than stretch the figure past its
       neighbours. */
    max-width: 7.6rem;
    flex-wrap: wrap;
    display: flex;
    align-items: center;
    justify-content: center;
    gap: .3rem;
    padding: .18rem .4rem;
    border: 1px solid color-mix(in srgb, var(--instrument) 45%, var(--edge));
    border-radius: 10px;
    color: var(--ink);
    background: color-mix(in srgb, var(--instrument) 10%, var(--surface));
    white-space: nowrap;
    animation: readout-in 200ms ease-out;
  }
  /* A lone vessel is large and reaches the edge of the bench: there is no room
     below its name, and there is beside it. */
  .roomy .instrument-readout { top: 50%; left: calc(100% + .5rem); translate: 0 -50%; }
  .readout-glyph { font-size: 24px; line-height: 1; }
  .readout-value { font-size: 15px; font-weight: 800; font-variant-numeric: tabular-nums; }
  .readout-unit { color: var(--dim); font-size: 11px; font-weight: 700; }
  @keyframes readout-in {
    from { opacity: 0; transform: translateY(-3px); }
    to { opacity: 1; transform: translateY(0); }
  }
  .persistent-readout small { color: var(--dim); font-size: .55rem; }
  .persistent-readout strong { font-variant-numeric: tabular-nums; }
  .caption-heading {
    display: flex;
    align-items: center;
    justify-content: center;
    min-inline-size: 0;
    gap: 0.25rem;
  }
  .readings-toggle {
    display: grid;
    place-items: center;
    flex: none;
    width: 32px;
    height: 32px;
    padding: 0;
    border: 1px solid var(--edge);
    border-radius: 8px;
    background: var(--panel);
    color: var(--instrument);
    cursor: pointer;
  }
  .readings-toggle:hover, .readings-toggle[aria-expanded="true"] { border-color: var(--instrument); }
</style>
