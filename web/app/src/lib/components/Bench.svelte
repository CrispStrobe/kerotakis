<script lang="ts">
  import { onMount, type ComponentProps } from "svelte";
  import type { Scene } from "../host/EngineHost";
  import type { Effect } from "../magnitudes";
  import { flaskFrame, flaskScale } from "../glassware";
  import Vessel from "./Vessel.svelte";
  import BenchEffect from "./BenchEffect.svelte";
  import PourStage from "./PourStage.svelte";
  import { pourId, pourRunFor } from "../fx/pourRun";
  import type { PourRun } from "../fx/liquidMotion";
  import BenchIncident from "./BenchIncident.svelte";
  import { incidentEffects } from "../incidents";
  import StandaloneApparatus from "./StandaloneApparatus.svelte";
  import StarterCards from "./StarterCards.svelte";
  import NextIdeas from "./NextIdeas.svelte";
  import type { Starter, StarterGlass } from "../starters";
  import PourOverlay from "./PourOverlay.svelte";
  import { eligibleVessels, type TransferDraft } from "../pour";
  import { t } from "../i18n.svelte";
  import { benchIgnitionApproved } from "../ignitionBenchApproval";
  import { BENCH_DECK_TOP } from "../benchFooting";
  import { browserGpuEnvironment } from "../browserGpuEnvironment";
  import {
    createWebGpuEnvironmentPolicy,
    type WebGpuEnvironmentPolicy,
    type WebGpuEnvironmentSnapshot,
  } from "../webGpuLifecycle";
  import {
    attachWebGpuMetricsReporter,
    browserWebGpuMetricsReporterTarget,
    createWebGpuMetricsRegistry,
    type WebGpuMetricsRegistry,
  } from "../webGpuMetricsRegistry";
  import {
    BENCH_ZONES,
    apparatusPositionFor,
    positionFor,
    standingPosition,
    positionApparatus,
    apparatusRoute,
    positionVessel,
    placementsOverlap,
    tidyLayout,
    vesselContent,
    zoneAt,
    zoneFor,
    type BenchLayout,
    type BenchZone,
  } from "../benchLayout";

  let {
    scene,
    room = "discovery",
    register,
    selected,
    onselect,
    onmicroscope,
    ondropspecies,
    pristine = false,
    starters = [],
    starterBusy = false,
    onstarter,
    onlessons,
    nextIdeas = null,
    effects = {},
    titrationPlayback = null,
    onreadings,
    readingsVessel = null,
    transferFrom = null,
    transferDraft = null,
    ontransferfraction,
    ontransfercancel,
    deployedTool = null,
    deployedTarget = null,
    apparatusWorking = false,
    apparatusValues = {},
    layout,
    onmove,
    showZones = false,
    onopenperiodic,
    onopencabinet,
    onopensafety,
    onopenutilities,
    missionName = null,
    missionDone = 0,
    missionTotal = 0,
    missionEvidence = false,
    onopenmission,
    onremove,
    gpuMetricsRegistry = createWebGpuMetricsRegistry(),
  }: {
    scene: Scene | null;
    room?: "discovery" | "research" | "orbital";
    register: string;
    selected: number;
    onselect: (id: number) => void;
    onmicroscope?: (id: number, species: string) => void;
    ondropspecies?: (id: number, payload: { key: string; phase: string }) => void;
    effects?: Record<number, Effect[]>;
    titrationPlayback?: { vessel: number; delivered: number; total: number } | null;
    /** Nothing has been done yet: the bench may offer ready-made starts. */
    pristine?: boolean;
    starters?: Starter[];
    starterBusy?: boolean;
    onstarter?: (starter: Starter, choice: StarterGlass) => void;
    onlessons?: () => void;
    /** What the "What next?" panel needs, or null when it has no place. */
    nextIdeas?: ComponentProps<typeof NextIdeas> | null;
    onreadings?: (vessel: number) => void;
    readingsVessel?: number | null;
    transferFrom?: number | null;
    /** The pour being composed, so its chooser can stand on the stage. */
    transferDraft?: TransferDraft | null;
    ontransferfraction?: (fraction: number) => void;
    ontransfercancel?: () => void;
    deployedTool?: string | null;
    deployedTarget?: number | null;
    apparatusWorking?: boolean;
    apparatusValues?: Record<string, number | string>;
    layout: BenchLayout;
    onmove?: (layout: BenchLayout) => void;
    showZones?: boolean;
    onopenperiodic?: () => void;
    onopencabinet?: () => void;
    onopensafety?: () => void;
    onopenutilities?: () => void;
    missionName?: string | null;
    missionDone?: number;
    missionTotal?: number;
    missionEvidence?: boolean;
    onopenmission?: () => void;
    onremove?: (vessel: number) => void;
    /** Optional injection seam for a local diagnostics probe. */
    gpuMetricsRegistry?: WebGpuMetricsRegistry;
  } = $props();

  let workSurface = $state<HTMLDivElement | null>(null);
  let dragged = $state<number | null>(null);
  let dropZone = $state<BenchZone | null>(null);
  let dragPreview = $state<{ vessel: number; x: number; y: number } | null>(null);
  let pointerDrag: { vessel: number; pointer: number; startX: number; startY: number; moved: boolean } | null = null;
  let apparatusPreview = $state<{ tool: string; x: number; y: number } | null>(null);
  let apparatusPointer = $state<{ tool: string; pointer: number; startX: number; startY: number; moved: boolean } | null>(null);
  let moveMessage = $state("");
  let messageTimer: ReturnType<typeof setTimeout> | undefined;
  let gpuClock = $state(Date.now());
  let gpuPolicy = $state<WebGpuEnvironmentPolicy | null>(null);
  let gpuSnapshot = $state<WebGpuEnvironmentSnapshot>({
    lifecycle: { status: "idle" },
    decision: { backend: "lightweight", reason: "effect-not-approved" },
    preferredCanvasFormat: null,
  });
  const FREESTANDING_TOOLS = ["grind", "centrifuge", "burette", "evaporate", "dilute"];

  const spatialEffects = $derived(
    Object.values(effects)
      .flat()
      .filter((effect) =>
        effect.operation
        && effect.source !== undefined
        && effect.target !== undefined
        && Date.now() - effect.at < (effect.durationMs ?? 4000)
      ),
  );
  /**
   * GUI-137. A pour is acted out: the glass is carried over, tipped and set
   * back. Each accepted transfer gets one run, shared by the vessel it
   * leaves, the stream and the vessel it enters. With reduced motion, or
   * before there is a frame clock, there are none and the line stays.
   */
  const motionQuery = typeof matchMedia === "undefined" ? null : matchMedia("(prefers-reduced-motion: reduce)");
  let calm = $state(motionQuery?.matches ?? true);
  onMount(() => {
    const changed = () => { calm = motionQuery?.matches ?? true; };
    motionQuery?.addEventListener?.("change", changed);
    return () => motionQuery?.removeEventListener?.("change", changed);
  });
  /** Every accepted pour, whether it is acted out, and until when its effect lives. */
  const runsSeen = new Map<string, { run: PourRun | null; until: number; over: boolean }>();
  let runsOver = $state(0);
  const pourRuns = $derived.by((): PourRun[] => {
    void runsOver;
    const wanted = new Map(spatialEffects.filter((effect) => effect.operation === "pour").map((effect) => [pourId(effect), effect]));
    for (const [key, seen] of runsSeen) {
      // Switching to reduced motion during a queued pour settles the
      // whole queue. Switching back must not replay old transfers.
      if (calm) seen.over = true;
      if (wanted.has(key)) continue;
      // A pour that stood in line outlives its effect. One whose effect went
      // early belongs to a bench that has been cleared.
      if (!seen.run || seen.over || Date.now() < seen.until - 100) runsSeen.delete(key);
    }
    for (const [key, effect] of wanted) {
      if (runsSeen.has(key)) continue;
      const ahead = [...runsSeen.values()].flatMap((seen) => (seen.run && !seen.over ? [seen.run] : []));
      runsSeen.set(key, {
        run: calm ? null : pourRunFor($state.snapshot(effect) as typeof effect, (id) => {
          const vessel = scene?.vessels.find((candidate) => candidate.id === id);
          return vessel ? { kind: vessel.label, x: positionFor(layout, id).x } : null;
        }, ahead, { wall: Date.now(), frame: performance.now() }),
        until: effect.at + (effect.durationMs ?? 4000),
        over: calm,
      });
    }
    return [...runsSeen.values()].flatMap((seen) => (seen.run && !seen.over ? [seen.run] : []));
  });
  const pourOver = (run: PourRun) => {
    const seen = runsSeen.get(run.id);
    if (seen) seen.over = true;
    runsOver += 1;
  };
  /** It has, or had, a run: one that has finished is over, not a line. */
  const actedOut = (effect: Effect) => {
    void pourRuns; // what fills `runsSeen`, and what a redraw has to follow
    return Boolean(runsSeen.get(pourId(effect))?.run);
  };
  const poursFrom = (id: number) => pourRuns.filter((run) => run.source === id);
  const poursInto = (id: number) => pourRuns.filter((run) => run.target === id);
  /** Which way a pour that is not acted out leaves its glass. */
  function pourSide(effect: Effect): number {
    if (effect.source === undefined || effect.target === undefined) return 1;
    return placement(effect.target).x < placement(effect.source).x ? -1 : 1;
  }
  const spatialLayoutKey = $derived(
    JSON.stringify({ placements: layout.placements, preview: dragPreview }),
  );
  const incidents = $derived(incidentEffects(effects));
  const gpuApproved = $derived(benchIgnitionApproved(effects, gpuClock));
  const standaloneWorking = $derived(
    apparatusWorking || (deployedTool === "burette" && titrationPlayback !== null),
  );

  $effect(() => {
    const now = Date.now();
    gpuClock = now;
    const nextExpiry = Object.values(effects).flat()
      .filter((effect) => effect.kind === "ignite" && effect.at <= now)
      .map((effect) => effect.at + (effect.durationMs ?? 3000))
      .filter((expiry) => expiry > now)
      .sort((left, right) => right - left)[0];
    if (nextExpiry === undefined) return;
    const delay = Math.min(2_147_483_647, Math.max(0, nextExpiry - now + 1));
    const timer = globalThis.setTimeout(() => (gpuClock = Date.now()), delay);
    return () => globalThis.clearTimeout(timer);
  });

  $effect(() => gpuPolicy?.setEffectApproved(gpuApproved));

  onMount(() => {
    const reporterTarget = browserWebGpuMetricsReporterTarget();
    const detachMetricsReporter = reporterTarget
      ? attachWebGpuMetricsReporter(reporterTarget, gpuMetricsRegistry)
      : () => undefined;
    const environment = browserGpuEnvironment();
    if (!environment) return () => { detachMetricsReporter(); gpuMetricsRegistry.dispose(); };
    const policy = createWebGpuEnvironmentPolicy({
      provider: environment.provider,
      reducedMotion: environment.reducedMotion,
      document: environment.document,
      effectApproved: gpuApproved,
      headless: environment.headless,
    });
    gpuPolicy = policy;
    const unsubscribe = policy.subscribe((snapshot) => (gpuSnapshot = snapshot));
    policy.start();
    return () => {
      detachMetricsReporter();
      unsubscribe();
      policy.dispose();
      if (gpuPolicy === policy) gpuPolicy = null;
      gpuSnapshot = {
        lifecycle: { status: "fallback", reason: "stopped" },
        decision: { backend: "lightweight", reason: "effect-not-approved" },
        preferredCanvasFormat: null,
      };
      gpuMetricsRegistry.dispose();
    };
  });

  const latestApparatusEffect = (vessel: number, kind: string) =>
    [...(effects[vessel] ?? [])].reverse().find((effect) =>
      kind === "dilute" ? effect.kind === "swirl" && effect.dilution !== undefined : effect.kind === kind,
    );
  const transientSpin = $derived.by(() => {
    let active: { target: number; effect: Effect } | undefined;
    for (const vessel of scene?.vessels ?? []) {
      if (deployedTool === "centrifuge" && deployedTarget === vessel.id) continue;
      const effect = latestApparatusEffect(vessel.id, "centrifuge");
      if (effect && (!active || effect.at > active.effect.at)) active = { target: vessel.id, effect };
    }
    return active;
  });

  const apparatusName = (tool: string) =>
    tool === "grind"
      ? "mortar"
      : tool === "centrifuge"
        ? "mini centrifuge"
        : tool === "evaporate"
          ? "evaporating dish"
          : tool === "dilute"
            ? "wash bottle"
          : "burette and stand";

  const standing = (vessel: number) =>
    standingPosition(layout, vessel, scene?.vessels.length === 1);

  // The full four-column counter scrolls on a phone. A well-spaced pair
  // can share the visible width, including its outflow and labels. Use
  // committed positions so a drag never moves its coordinate system.
  const frameCm = $derived(flaskFrame(scene?.vessels.map(v => v.label) ?? []));
  const paired = $derived.by(() => {
    if (scene?.vessels.length !== 2 || deployedTool) return false;
    const [left, right] = scene.vessels.map(v => standing(v.id).x).sort((a, b) => a - b);
    return left! >= .2 && right! <= .8 && right! - left! >= .4;
  });

  const placement = (vessel: number) =>
    dragPreview?.vessel === vessel ? dragPreview : standing(vessel);

  /** Put a freestanding machine in the clear lane above or below its target.
   * It remains visually aligned with the vessel without becoming vessel
   * contents or covering neighbouring glassware. */
  function apparatusPlacement(target: number) {
    const anchor = placement(target);
    return {
      // A drag preview carries no zone; the vessel's stored placement does.
      zone: "zone" in anchor ? anchor.zone : positionFor(layout, target).zone,
      x: anchor.x,
      // The lane above is further BACK on the same bench top, never off
      // the back of it: GUI-114 clamps to the counter's far edge.
      y: anchor.y >= 0.5
        ? Math.max(BENCH_DECK_TOP, anchor.y - 0.48)
        : Math.min(0.88, anchor.y + 0.48),
    };
  }

  function machinePlacement(tool: string, target: number) {
    if (apparatusPreview?.tool === tool) {
      return { zone: zoneAt(apparatusPreview.x), x: apparatusPreview.x, y: apparatusPreview.y };
    }
    return apparatusPositionFor(layout, tool, apparatusPlacement(target));
  }

  function vesselPlacementBlocked(vessel: number, candidate: { x: number; y: number }): boolean {
    const byVessel = scene?.vessels.some(
      (other) => other.id !== vessel && placementsOverlap(candidate, standing(other.id)),
    ) ?? false;
    if (byVessel) return true;
    if (deployedTarget === null || !deployedTool || !FREESTANDING_TOOLS.includes(deployedTool)) return false;
    return placementsOverlap(candidate, machinePlacement(deployedTool, deployedTarget), 0.15, 0.22);
  }

  function apparatusPlacementBlocked(candidate: { x: number; y: number }): boolean {
    return scene?.vessels.some(
      (vessel) => placementsOverlap(candidate, standing(vessel.id), 0.15, 0.22),
    ) ?? false;
  }

  const vesselDropInvalid = $derived(
    dragPreview ? vesselPlacementBlocked(dragPreview.vessel, dragPreview) : false,
  );
  const apparatusDropInvalid = $derived(
    apparatusPreview ? apparatusPlacementBlocked(apparatusPreview) : false,
  );

  function announceMove(message: string) {
    moveMessage = message;
    if (messageTimer) clearTimeout(messageTimer);
    messageTimer = setTimeout(() => (moveMessage = ""), 2600);
  }

  function surfacePosition(clientX: number, clientY: number) {
    if (!workSurface) return null;
    const rect = workSurface.getBoundingClientRect();
    if (rect.width <= 0 || rect.height <= 0) return null;
    return { x: (clientX - rect.left) / rect.width, y: (clientY - rect.top) / rect.height };
  }

  function placeAt(vessel: number, x: number, y: number) {
    const next = positionVessel(layout, vessel, x, y);
    const candidate = positionFor(next, vessel);
    if (vesselPlacementBlocked(vessel, candidate)) {
      onselect(vessel);
      announceMove(t("That space is occupied. Move the other vessel or instrument first."));
      return;
    }
    onmove?.(next);
    onselect(vessel);
    announceMove(t("vessel v{vessel} moved to {zone}", {
      vessel: vessel + 1,
      zone: t(zoneFor(next, vessel)),
    }));
  }

  /** Which vessel has its move controls open, if any. */
  let placementOpen = $state<number | null>(null);
  $effect(() => {
    if (placementOpen !== null && placementOpen !== selected) placementOpen = null;
  });

  function nudge(vessel: number, dx: number, dy: number) {
    const current = standing(vessel);
    placeAt(vessel, current.x + dx, current.y + dy);
  }

  function startPointer(event: PointerEvent, vessel: number) {
    const target = event.target;
    if (event.button !== 0 || !(target instanceof Element)
      || target.closest(".placement-controls, button:not(.glassbtn), summary, input, select, a")) return;
    pointerDrag = { vessel, pointer: event.pointerId, startX: event.clientX, startY: event.clientY, moved: false };
    if (!target.closest(".glassbtn")) onselect(vessel);
  }

  function trackPointer(event: PointerEvent) {
    if (!pointerDrag || pointerDrag.pointer !== event.pointerId) return;
    if (!pointerDrag.moved) {
      if (Math.hypot(event.clientX - pointerDrag.startX, event.clientY - pointerDrag.startY) < 6) return;
      pointerDrag.moved = true;
      // Capture a drag once it starts. Capturing pointerdown retargets the
      // click away from the glass or the solid inside it.
      (event.currentTarget as HTMLElement).setPointerCapture(event.pointerId);
      onselect(pointerDrag.vessel);
    }
    const p = surfacePosition(event.clientX, event.clientY);
    if (!p) return;
    event.preventDefault();
    dragged = pointerDrag.vessel;
    const previewLayout = positionVessel(layout, pointerDrag.vessel, p.x, p.y);
    dragPreview = { vessel: pointerDrag.vessel, ...positionFor(previewLayout, pointerDrag.vessel) };
    dropZone = p.x < 1 / 3 ? "prepare" : p.x > 2 / 3 ? "analyse" : "react";
  }

  function finishPointer(event: PointerEvent) {
    if (!pointerDrag || pointerDrag.pointer !== event.pointerId) return;
    if (pointerDrag.moved && dragPreview) {
      event.preventDefault();
      placeAt(pointerDrag.vessel, dragPreview.x, dragPreview.y);
    }
    pointerDrag = null;
    dragPreview = null;
    dragged = null;
    dropZone = null;
  }

  function placeApparatusAt(tool: string, target: number, x: number, y: number) {
    const next = positionApparatus(layout, tool, x, y);
    const candidate = apparatusPositionFor(next, tool, { zone: zoneAt(x), x, y });
    if (apparatusPlacementBlocked(candidate)) {
      onselect(target);
      announceMove(t("That space is occupied. Move the other vessel or instrument first."));
      return;
    }
    onmove?.(next);
    onselect(target);
    announceMove(t("{tool} moved on the bench", { tool: t(apparatusName(tool)) }));
  }

  function startApparatusPointer(event: PointerEvent, tool: string, target: number) {
    if (event.button !== 0) return;
    event.stopPropagation();
    apparatusPointer = { tool, pointer: event.pointerId, startX: event.clientX, startY: event.clientY, moved: false };
    (event.currentTarget as HTMLElement).setPointerCapture(event.pointerId);
    onselect(target);
  }

  function trackApparatusPointer(event: PointerEvent) {
    if (!apparatusPointer || apparatusPointer.pointer !== event.pointerId) return;
    if (!apparatusPointer.moved && Math.hypot(event.clientX - apparatusPointer.startX, event.clientY - apparatusPointer.startY) < 6) return;
    apparatusPointer.moved = true;
    const p = surfacePosition(event.clientX, event.clientY);
    if (!p) return;
    event.preventDefault();
    const previewLayout = positionApparatus(layout, apparatusPointer.tool, p.x, p.y);
    const placed = previewLayout.apparatus[apparatusPointer.tool]!;
    apparatusPreview = { tool: apparatusPointer.tool, x: placed.x, y: placed.y };
  }

  function finishApparatusPointer(event: PointerEvent, target: number) {
    if (!apparatusPointer || apparatusPointer.pointer !== event.pointerId) return;
    if (apparatusPointer.moved && apparatusPreview) {
      event.preventDefault();
      placeApparatusAt(apparatusPointer.tool, target, apparatusPreview.x, apparatusPreview.y);
    }
    apparatusPointer = null;
    apparatusPreview = null;
  }

  function nudgeApparatus(tool: string, target: number, dx: number, dy: number) {
    const current = machinePlacement(tool, target);
    placeApparatusAt(tool, target, current.x + dx, current.y + dy);
  }

  /**
   * GUI-094: one press puts the bench back in reading order — what is
   * holding something first, empty glassware last. Presentation only: it
   * writes placements, which is the same client-side state a drag writes
   * and which the session already persists, and sends nothing to the
   * engine. Vessel ids, contents and history are untouched.
   */
  const tidyable = $derived((scene?.vessels.length ?? 0) > 1 && Boolean(onmove));
  function tidyBench() {
    if (!scene) return;
    const next = tidyLayout(
      layout,
      scene.vessels.map((vessel) => ({ id: vessel.id, content: vesselContent(vessel) })),
    );
    onmove?.(next);
    announceMove(t("bench tidied — full vessels first, empty ones last"));
  }

  function apparatusKeydown(event: KeyboardEvent, tool: string, target: number) {
    if (event.key === "Enter" || event.key === " ") {
      event.preventDefault();
      onselect(target);
      return;
    }
    const movement: Record<string, [number, number]> = {
      ArrowLeft: [-0.04, 0], ArrowRight: [0.04, 0], ArrowUp: [0, -0.05], ArrowDown: [0, 0.05],
    };
    const delta = movement[event.key];
    if (!delta) return;
    event.preventDefault();
    nudgeApparatus(tool, target, delta[0], delta[1]);
  }
</script>

<section class="bench" data-room={room} aria-label={t("the bench")}>
  <div class="lab-backdrop" aria-hidden="true"></div>
  <div class="wall-controls">
    {#if onopenperiodic}
      <button
        class="wall-poster"
        aria-label={t("open periodic table")}
        title={t("periodic table")}
        onclick={onopenperiodic}
      >
        <span class="poster-grid" aria-hidden="true">
          {#each ["H", "He", "Li", "C", "N", "O", "Na", "Mg", "Cl", "Fe", "Cu", "Ag"] as symbol, index}
            <span class:hot-cell={index === 0 || index === 5} class:metal-cell={index > 5}>{symbol}</span>
          {/each}
        </span>
      </button>
    {/if}
    {#if onopencabinet}
      <button class="wall-cabinet" aria-label={t("equipment")} onclick={onopencabinet}>
        <span class="cabinet-drawing" aria-hidden="true">
          <span></span><span></span><span></span><span></span>
        </span>
        <span class="poster-copy">
          <strong>{t("equipment")}</strong>
        </span>
      </button>
    {/if}
    {#if onopenutilities}
      <button class="wall-utilities" aria-label={t("open utility station")} title={t("utility station")} onclick={onopenutilities}>
        <span aria-hidden="true">⌁</span><i aria-hidden="true"></i>
      </button>
    {/if}
    {#if onopensafety}
      <button class="wall-safety" aria-label={t("open safety station")} title={t("safety station")} onclick={onopensafety}>
        <span aria-hidden="true">✦</span>
      </button>
    {/if}
    {#if tidyable}
      <button
        class="tidy-toggle"
        aria-label={t("tidy bench")}
        title={t("arrange the bench: full vessels first, empty ones last")}
        onclick={tidyBench}
      >
        <span aria-hidden="true">⇲</span>
        <span class="tidy-label">{t("tidy bench")}</span>
      </button>
    {/if}
  </div>
  {#if missionName && onopenmission}
    <button
      class="mission-briefing"
      aria-label={t("open mission journal for {name}", { name: missionName })}
      onclick={onopenmission}
    >
      <span class="briefing-mark" aria-hidden="true">◆</span>
      <span class="briefing-copy">
        <small>{t("mission briefing")}</small>
        <strong>{missionName}</strong>
      </span>
      <span class="briefing-progress">
        <b>{missionDone}/{missionTotal}</b>
        <small>{t(missionEvidence ? "evidence" : "steps")}</small>
      </span>
      <span class="briefing-open" aria-hidden="true">▤</span>
    </button>
  {/if}
  {#if scene}
    {#each spatialEffects as effect (effect.at + ":" + effect.source + ":" + effect.target + ":" + effect.operation)}
      {#if !actedOut(effect)}
        <BenchEffect {effect} layoutKey={spatialLayoutKey} pourSide={pourSide(effect)} />
      {/if}
    {/each}
    {#each pourRuns as run (run.id)}
      <PourStage {run} targetKind={scene.vessels.find((vessel) => vessel.id === run.target)?.label ?? "beaker"} onover={() => pourOver(run)} />
    {/each}

    <div
      class="work-surface"
      class:paired
      bind:this={workSurface}
      role="group"
      aria-label={t("free-positioned laboratory bench")}
    >
      {#each incidents as effect (effect.at + ":" + effect.source + ":" + effect.kind)}
        {@const incidentPosition = positionFor(layout, effect.source ?? 0)}
        <BenchIncident {effect} x={incidentPosition.x} y={incidentPosition.y} />
      {/each}
      <!-- GUI-114. The counter itself. `.bench` paints a wall above and a
           front lip along the bottom of the scroll area; between them was
           nothing, and every vessel stood in that nothing. This is the top
           the glassware rests on, from its far edge down to the lip, drawn
           behind everything that stands on it. -->
      <div class="bench-deck" aria-hidden="true" style={`--deck-top:${BENCH_DECK_TOP * 100}%`}></div>
      {#if showZones || dropZone !== null}
        <div class="zone-guides" aria-label={t("bench work zones")}>
          {#each BENCH_ZONES as zone (zone)}
            {@const zoneCount = scene.vessels.filter(
              // i18n-ok: `v.id` is a vessel handle (v1, v2), never shown as prose.
              (v) => zoneFor(layout, v.id) === zone,
            ).length}
            <section
              class="work-zone"
              class:drop-target={dropZone === zone}
              class:drop-invalid={dropZone === zone && vesselDropInvalid}
              data-zone={zone}
              aria-label={t("{zone} work zone", { zone: t(zone) })}
            >
              <header>
                <span class="zone-icon" aria-hidden="true">{zone === "prepare" ? "◒" : zone === "react" ? "⚡" : "⌁"}</span>
                <span><strong>{t(zone)}</strong></span>
                <span class="zone-count">{zoneCount}</span>
              </header>
            </section>
          {/each}
        </div>
      {/if}
      {#each scene.vessels as vessel (vessel.id)}
        {@const p = placement(vessel.id)}
        <section
          class="vessel-position"
          class:moving={dragged === vessel.id}
          class:invalid-drop={dragged === vessel.id && vesselDropInvalid}
          style={`left:${p.x * 100}%;top:${p.y * 100}%`}
          aria-label={t("vessel v{vessel} placement", { vessel: vessel.id + 1 })}
          onpointerdown={(event) => startPointer(event, vessel.id)}
          onpointermove={trackPointer}
          onpointerup={finishPointer}
          onpointercancel={finishPointer}
        >
          <span class="connection-port port-in" data-port="in" aria-hidden="true"></span>
          <Vessel
            {vessel}
            {register}
            drawingScale={flaskScale(vessel.label, frameCm)}
            roomy={(scene?.vessels.length ?? 0) === 1}
            crowded={(scene?.vessels.length ?? 0) > 4}
            selected={vessel.id === selected}
            transferTarget={transferFrom !== null && vessel.id !== transferFrom}
            {onselect}
            {onmicroscope}
            {ondropspecies}
            effects={effects[vessel.id] ?? []}
            gpuIgnition={gpuSnapshot}
            {gpuMetricsRegistry}
            titrationPlayback={deployedTool !== "burette" && titrationPlayback?.vessel === vessel.id ? titrationPlayback : null}
            {onreadings}
            readingsOpen={readingsVessel === vessel.id}
            pourOut={poursFrom(vessel.id)}
            pourIn={poursInto(vessel.id)}
            deployedTool={vessel.id === deployedTarget && !FREESTANDING_TOOLS.includes(deployedTool ?? "") ? deployedTool : null}
            linkedTool={vessel.id === deployedTarget && FREESTANDING_TOOLS.includes(deployedTool ?? "") ? deployedTool : null}
            apparatusWorking={vessel.id === deployedTarget && apparatusWorking}
            {apparatusValues}
          />
          <span class="connection-port port-out" data-port="out" aria-hidden="true"></span>
          {#if vessel.id === selected}
            <div class="placement-controls" role="group" aria-label={t("move vessel v{vessel}", { vessel: vessel.id + 1 })}>
              <button
                class="placement-toggle"
                aria-expanded={placementOpen === vessel.id}
                aria-label={t("placement options for v{vessel}", { vessel: vessel.id + 1 })}
                title={t("move or remove this vessel")}
                onclick={() =>
                  (placementOpen = placementOpen === vessel.id ? null : vessel.id)}
              >⋯</button>
              {#if placementOpen === vessel.id}
              <button aria-label={t("move vessel v{vessel} left", { vessel: vessel.id + 1 })} onclick={() => nudge(vessel.id, -0.05, 0)}>←</button>
              <button aria-label={t("move vessel v{vessel} up", { vessel: vessel.id + 1 })} onclick={() => nudge(vessel.id, 0, -0.06)}>↑</button>
              <button aria-label={t("move vessel v{vessel} down", { vessel: vessel.id + 1 })} onclick={() => nudge(vessel.id, 0, 0.06)}>↓</button>
              <button aria-label={t("move vessel v{vessel} right", { vessel: vessel.id + 1 })} onclick={() => nudge(vessel.id, 0.05, 0)}>→</button>
              {#if onremove}
                <button class="remove" aria-label={t("manage or remove vessel v{vessel}", { vessel: vessel.id + 1 })} title={t("manage or remove vessel")} onclick={() => onremove(vessel.id)}>×</button>
              {/if}
              {/if}
            </div>
          {/if}
        </section>
      {/each}
      <!-- The pour chooser stands with the vessel it pours out of, not in a
           bar above the stage. Outside `.vessel-position` on purpose: that
           element owns the drag pointer handlers, and a tap on "75%" is not
           the start of a drag. -->
      {#if transferDraft}
        {@const source = transferDraft.from}
        {@const anchor = source === null ? null : placement(source)}
        <PourOverlay
          draft={transferDraft}
          eligible={eligibleVessels(transferDraft, scene.vessels).length}
          x={anchor?.x ?? null}
          y={anchor?.y ?? null}
          onfraction={(fraction) => ontransferfraction?.(fraction)}
          oncancel={() => ontransfercancel?.()}
        />
      {/if}
      {#if transientSpin}
        {@const position = machinePlacement("centrifuge", transientSpin.target)}
        <div class="apparatus-position transient-apparatus"
          style={`left:${position.x * 100}%;top:${position.y * 100}%`}>
          {#key transientSpin.effect.at}
            <StandaloneApparatus tool="centrifuge" target={transientSpin.target} effect={transientSpin.effect} />
          {/key}
        </div>
      {:else if deployedTarget !== null && deployedTool && FREESTANDING_TOOLS.includes(deployedTool)}
        {@const machinePosition = machinePlacement(deployedTool, deployedTarget)}
        {@const targetPosition = placement(deployedTarget)}
        {@const route = apparatusRoute(machinePosition, targetPosition)}
        {@const apparatusEffect = latestApparatusEffect(deployedTarget, deployedTool)}
        {@const spin = apparatusEffect?.centrifuge}
        {@const stationWorking = standaloneWorking || Boolean(spin && spin.rpm > 0 && spin.seconds > 0)}
        <svg
          class="apparatus-target-link"
          class:working={stationWorking}
          class:physical={deployedTool === "burette"}
          viewBox="0 0 100 100"
          preserveAspectRatio="none"
          aria-hidden="true"
        >
          <path
            class="route-shadow"
            d={`M ${route.from.x * 100} ${route.from.y * 100} C ${route.control1.x * 100} ${route.control1.y * 100}, ${route.control2.x * 100} ${route.control2.y * 100}, ${route.to.x * 100} ${route.to.y * 100}`}
          />
          <path
            class="route-line"
            d={`M ${route.from.x * 100} ${route.from.y * 100} C ${route.control1.x * 100} ${route.control1.y * 100}, ${route.control2.x * 100} ${route.control2.y * 100}, ${route.to.x * 100} ${route.to.y * 100}`}
          />
          <circle cx={route.from.x * 100} cy={route.from.y * 100} r="0.65" />
          <circle cx={route.to.x * 100} cy={route.to.y * 100} r="0.65" />
        </svg>
        <span
          class="apparatus-target-badge"
          style={`left:${route.midpoint.x * 100}%;top:${route.midpoint.y * 100}%`}
          aria-hidden="true"
        >v{deployedTarget + 1}</span>
        <div
          class="apparatus-position"
          class:moving={apparatusPointer?.tool === deployedTool}
          class:invalid-drop={apparatusPointer?.tool === deployedTool && apparatusDropInvalid}
          style={`left:${machinePosition.x * 100}%;top:${machinePosition.y * 100}%`}
          role="button"
          tabindex="0"
          title={t("drag or use arrow keys to move")}
          aria-label={`${t("{tool} workstation for vessel v{vessel}", { tool: t(apparatusName(deployedTool)), vessel: deployedTarget + 1 })}. ${t(stationWorking ? "running…" : "ready")}. ${t("drag or use arrow keys to move")}`}
          onpointerdown={(event) => startApparatusPointer(event, deployedTool, deployedTarget)}
          onpointermove={trackApparatusPointer}
          onpointerup={(event) => finishApparatusPointer(event, deployedTarget)}
          onpointercancel={(event) => finishApparatusPointer(event, deployedTarget)}
          onkeydown={(event) => apparatusKeydown(event, deployedTool, deployedTarget)}
        >
          <span class="apparatus-grip" aria-hidden="true">⠿</span>
          {#key apparatusEffect?.at}
            <StandaloneApparatus
              tool={deployedTool}
              target={deployedTarget}
              working={stationWorking}
              intensity={apparatusEffect?.magnitude ?? 0.5}
              effect={apparatusEffect}
              values={deployedTool === "burette"
                ? {
                    ...apparatusValues,
                    delivered: titrationPlayback?.delivered ?? 0,
                    total: titrationPlayback?.total ?? 0,
                  }
                : apparatusValues}
            />
          {/key}
        </div>
      {/if}
      {#if dragged !== null}<div class="drop-callout" class:invalid={vesselDropInvalid}>{t(vesselDropInvalid ? "space occupied" : "place vessel here")}</div>{/if}
      {#if apparatusPointer}<div class="drop-callout" class:invalid={apparatusDropInvalid}>{t(apparatusDropInvalid ? "space occupied" : "place instrument here")}</div>{/if}
    </div>
    {#if pristine && onstarter}
      <StarterCards {starters} disabled={starterBusy} onstart={onstarter} {onlessons} />
    {/if}
    {#if nextIdeas && dragged === null}
      <NextIdeas {...nextIdeas} />
    {/if}
    <p class="move-status" aria-live="polite">{moveMessage}</p>
  {:else}
    <p class="empty">{t("The bench is warming up…")}</p>
  {/if}
</section>

<style>
  /* GUI-121 — 384px, not 24rem, and the difference is a whole control
     strip. This is a LAYOUT minimum (how much counter you need in order
     to stand glassware on it), not prose, so it must not grow with the
     reader's type. At 200% text zoom 24rem is 768 px, which left the
     bench pane's ~860 px with about thirty for everything below: the
     VesselActionDock was pushed clean out of `.bench-pane` and clipped
     away by its `overflow: hidden`. The selected vessel's name, its
     volume and temperature, its contents, and the "show all",
     "measurement tools" and "equipment cabinet" buttons were not painted
     at all — and unlike the list inside `.bench`, which scrolls, there
     was nothing to scroll to reach them.

     384 px is 24rem at a 16 px root, so nothing changes at 100%.

     GUI-122 finished the sentence: there is something to scroll now.
     `.bench-pane` carries its own scroller, and this floor is half of
     what makes the stage the LAST thing to leave rather than the first —
     the other half is that the chrome at the two ends of that column is
     `flex: none` and capped, so neither end can fill the pane. At 200%
     text zoom the pane is 371 px and this floor is 384, so the stage is
     larger than the pane it sits in: a reader who scrolls loses the
     equation block or reaches the dock, and never loses the counter. */
  .bench {
    flex: 1;
    /* A column, so that the counter takes what the row of wall controls
       leaves. As a block it took the whole height below that row, and the
       names under the glassware were always 56 px out of view. */
    display: flex;
    flex-direction: column;
    min-height: 384px;
    /* No gutter at the sides and none above the lip: the counter runs from
       edge to edge, and any gap there showed the pane's white through it. */
    padding: 2.7rem 0 2.2rem;
    overflow: auto;
    position: relative;
    /* The counter the glassware stands on. */
    background:
      radial-gradient(ellipse at 50% 22%, color-mix(in srgb, var(--primary) 9%, transparent), transparent 48%),
      linear-gradient(to bottom, color-mix(in srgb, var(--surface-raised) 88%, var(--surface)) 0 58%, transparent 58%),
      linear-gradient(
        to bottom,
        transparent calc(100% - 2.6rem),
        var(--bench-top) calc(100% - 2.6rem),
        var(--bench-top) calc(100% - 2.2rem),
        var(--bench-front) calc(100% - 2.2rem)
      );
    isolation: isolate;
  }
  .bench::after {
    content: "";
    position: absolute;
    inset: auto 0 0;
    height: 2.2rem;
    z-index: 1;
    pointer-events: none;
    background:
      linear-gradient(90deg, transparent 8%, color-mix(in srgb, var(--edge-strong) 30%, transparent) 8.2% 8.45%, transparent 8.65% 91.3%, color-mix(in srgb, var(--edge-strong) 30%, transparent) 91.55% 91.8%, transparent 92%),
      linear-gradient(to bottom, rgb(255 255 255 / 13%), transparent 30%);
  }
  .bench[data-room="discovery"] {
    --deck-top-colour: var(--room-discovery-deck);
    --deck-front-colour: var(--room-discovery-front);
    --deck-edge: var(--room-discovery-trim);
    background:
      radial-gradient(ellipse at 8% 0%, color-mix(in srgb, var(--action) 9%, transparent), transparent 24rem),
      radial-gradient(ellipse at 92% 0%, color-mix(in srgb, var(--instrument) 9%, transparent), transparent 24rem),
      linear-gradient(to bottom, color-mix(in srgb, var(--room-discovery-wall) 36%, var(--surface-raised)) 0 58%, transparent 58%),
      linear-gradient(to bottom, transparent calc(100% - 2.6rem), var(--room-discovery-trim) calc(100% - 2.6rem), var(--room-discovery-trim) calc(100% - 2.2rem), var(--room-discovery-front) calc(100% - 2.2rem));
  }
  .bench[data-room="research"] {
    --deck-top-colour: var(--room-research-deck);
    --deck-front-colour: var(--room-research-front);
    --deck-edge: var(--room-research-trim);
    background:
      radial-gradient(ellipse at 50% 22%, color-mix(in srgb, var(--room-research-glow) 18%, transparent), transparent 48%),
      linear-gradient(to bottom, color-mix(in srgb, var(--room-research-wall) 48%, var(--surface-raised)) 0 58%, transparent 58%),
      linear-gradient(to bottom, transparent calc(100% - 2.6rem), var(--room-research-trim) calc(100% - 2.6rem), var(--room-research-trim) calc(100% - 2.2rem), var(--room-research-front) calc(100% - 2.2rem));
  }
  .bench[data-room="orbital"] {
    --deck-top-colour: var(--room-orbital-deck);
    --deck-front-colour: var(--room-orbital-front);
    --deck-edge: var(--room-orbital-trim);
    background:
      radial-gradient(ellipse at 50% 5%, color-mix(in srgb, var(--room-orbital-glow) 20%, transparent), transparent 42%),
      linear-gradient(115deg, transparent 19%, color-mix(in srgb, var(--room-orbital-beam) 12%, transparent) 19.3% 21.5%, transparent 21.8% 78%, color-mix(in srgb, var(--room-orbital-beam) 12%, transparent) 78.3% 80.5%, transparent 80.8%),
      linear-gradient(to bottom, color-mix(in srgb, var(--room-orbital-wall) 48%, var(--surface-raised)) 0 58%, transparent 58%),
      linear-gradient(to bottom, transparent calc(100% - 2.6rem), var(--room-orbital-trim) calc(100% - 2.6rem), var(--room-orbital-trim) calc(100% - 2.2rem), var(--room-orbital-front) calc(100% - 2.2rem));
  }
  .lab-backdrop {
    position: absolute;
    inset: 0 0 2.6rem;
    z-index: -1;
    overflow: hidden;
    pointer-events: none;
    background-image:
      radial-gradient(circle, color-mix(in srgb, var(--edge-strong) 16%, transparent) 1px, transparent 1.2px),
      linear-gradient(115deg, color-mix(in srgb, var(--primary) 5%, transparent), transparent 42%, color-mix(in srgb, var(--hot) 5%, transparent));
    background-size: 18px 18px, 100% 100%;
    mask-image: linear-gradient(to bottom, black, transparent 82%);
  }
  .wall-controls { display: flex; align-items: center; flex-wrap: wrap; gap: .35rem; margin-bottom: .35rem; }
  .wall-poster {
    display: flex;
    align-items: center;
    gap: 0.55rem;
    min-height: max(48px, 3.125rem);
    min-width: 72px;
    justify-content: center;
    padding: 0.3rem 0.55rem;
    border: 1px solid color-mix(in srgb, var(--primary) 42%, var(--edge));
    border-radius: 11px;
    color: var(--ink);
    background: color-mix(in srgb, var(--surface) 92%, transparent);
    box-shadow: 0 4px 12px color-mix(in srgb, var(--shadow) 72%, transparent);
    font: inherit;
    text-align: left;
    cursor: pointer;
    transition: border-color 140ms ease, box-shadow 140ms ease, transform 140ms ease;
  }
  .wall-poster:hover,
  .wall-poster:focus-visible {
    border-color: var(--primary);
    box-shadow: 0 7px 18px var(--shadow);
    transform: translateY(-1px);
  }
  .poster-grid {
    width: 3.2rem;
    flex: none;
    display: grid;
    grid-template-columns: repeat(4, 1fr);
    gap: 2px;
  }
  .poster-grid span {
    display: grid;
    place-items: center;
    aspect-ratio: 1;
    border-radius: 2px;
    color: color-mix(in srgb, var(--primary) 86%, var(--ink));
    background: color-mix(in srgb, var(--primary) 15%, var(--surface));
    font-size: 0.35rem;
    font-weight: 850;
  }
  .poster-grid .hot-cell {
    color: color-mix(in srgb, var(--hot) 88%, var(--ink));
    background: color-mix(in srgb, var(--hot) 18%, var(--surface));
  }
  .poster-grid .metal-cell {
    color: color-mix(in srgb, var(--instrument) 90%, var(--ink));
    background: color-mix(in srgb, var(--instrument) 17%, var(--surface));
  }
  .poster-copy { min-width: 0; display: flex; flex-direction: column; }
  .poster-copy strong { font-size: 0.67rem; line-height: 1.1; }
  .wall-cabinet {
    display: flex;
    align-items: center;
    gap: .5rem;
    min-height: max(48px, 3.125rem);
    min-width: 72px;
    justify-content: center;
    padding: .3rem .55rem;
    border: 1px solid color-mix(in srgb, var(--action) 40%, var(--edge));
    border-radius: 10px;
    color: var(--ink);
    background: color-mix(in srgb, var(--surface) 92%, transparent);
    box-shadow: 0 4px 12px color-mix(in srgb, var(--shadow) 72%, transparent);
    font: inherit;
    text-align: left;
    cursor: pointer;
    transition: border-color 140ms ease, box-shadow 140ms ease, transform 140ms ease;
  }
  .wall-cabinet:hover,
  .wall-cabinet:focus-visible { border-color: var(--action); box-shadow: 0 7px 18px var(--shadow); transform: translateY(-1px); }
  .cabinet-drawing {
    width: 34px;
    height: 25px;
    display: grid;
    grid-template-columns: repeat(2, 1fr);
    gap: 2px;
    padding: 3px;
    border: 2px solid color-mix(in srgb, var(--action) 65%, var(--edge-strong));
    border-radius: 5px;
    background: color-mix(in srgb, var(--action) 9%, var(--surface));
  }
  .cabinet-drawing span { border-radius: 2px; background: color-mix(in srgb, var(--action) 45%, var(--surface)); }
  .tidy-toggle {
    margin-inline-start: auto;
    display: flex;
    align-items: center;
    gap: 0.35rem;
    min-height: 30px;
    padding: 0.25rem 0.55rem;
    border: 1px solid var(--edge);
    border-radius: 999px;
    color: var(--dim);
    background: color-mix(in srgb, var(--surface) 88%, transparent);
    font: inherit;
    font-size: 0.62rem;
    cursor: pointer;
  }
  .tidy-toggle:hover { color: var(--primary); border-color: var(--primary); }
  .wall-safety, .wall-utilities {
    position: relative;
    width: 36px;
    height: 36px;
    display: grid;
    place-items: center;
    border: 1px solid color-mix(in srgb, currentColor 50%, var(--edge));
    border-radius: 9px;
    background: color-mix(in srgb, currentColor 8%, var(--surface));
    cursor: pointer;
    font: inherit;
    font-size: 1.05rem;
  }
  .wall-safety { color: var(--success); }
  .wall-utilities { color: var(--instrument); }
  .wall-safety:hover, .wall-utilities:hover { border-color: currentColor; }
  .wall-utilities i { position: absolute; right: 5px; bottom: 5px; width: 6px; height: 6px; border-radius: 50%; background: var(--action); box-shadow: 0 0 0 2px var(--surface); }
  .wall-utilities:hover, .wall-utilities:focus-visible { border-color: var(--cool); transform: translateY(-1px); }
  .mission-briefing {
    margin: 0 auto .35rem;
    width: min(23rem, 100%);
    min-height: 52px;
    display: grid;
    grid-template-columns: auto minmax(0, 1fr) auto auto;
    align-items: center;
    gap: .55rem;
    padding: .42rem .55rem;
    border: 1px solid color-mix(in srgb, var(--discovery) 52%, var(--edge));
    border-radius: 13px;
    color: var(--ink);
    background:
      linear-gradient(100deg, color-mix(in srgb, var(--discovery) 15%, var(--surface)), color-mix(in srgb, var(--action) 8%, var(--surface)));
    box-shadow: 0 6px 17px color-mix(in srgb, var(--discovery) 18%, var(--shadow));
    font: inherit;
    text-align: left;
    cursor: pointer;
    transition: border-color 140ms ease, box-shadow 140ms ease, transform 140ms ease;
  }
  .mission-briefing:hover,
  .mission-briefing:focus-visible {
    border-color: var(--discovery);
    box-shadow: 0 9px 23px color-mix(in srgb, var(--discovery) 25%, var(--shadow));
    transform: translateY(-1px);
  }
  .briefing-mark {
    width: 34px;
    height: 34px;
    display: grid;
    place-items: center;
    border-radius: 11px;
    color: var(--on-accent);
    background: linear-gradient(145deg, var(--discovery), color-mix(in srgb, var(--discovery) 55%, var(--action)));
    box-shadow: 0 5px 12px color-mix(in srgb, var(--discovery) 28%, transparent);
  }
  .briefing-copy { min-width: 0; display: grid; gap: .08rem; }
  .briefing-copy small { color: var(--discovery); font-size: .5rem; font-weight: 850; letter-spacing: .1em; text-transform: uppercase; }
  .briefing-copy strong { overflow: hidden; font-size: .68rem; text-overflow: ellipsis; white-space: nowrap; }
  .briefing-progress { display: grid; justify-items: end; line-height: 1; }
  .briefing-progress b { color: var(--discovery); font-size: .7rem; }
  .briefing-progress small { margin-top: .2rem; color: var(--dim); font-size: .48rem; text-transform: uppercase; }
  .briefing-open { color: var(--discovery); font-size: 1rem; }
  .work-surface {
    position: relative;
    z-index: 2;
    width: 100%;
    min-width: 42rem;
    flex: 1 0 auto;
    min-height: 24rem;
    overflow: hidden;
  }
  @supports (width: 1cqw) {
    .work-surface {
      container-type: inline-size;
      /* Default vessel centres are 20% apart. Leave clearance for their borders. */
      --comparison-glass-max: calc(18cqw - 0.8rem - 2px);
    }
    .bench:has(.work-surface.paired) {
      container: paired-bench / inline-size;
      min-height: 288px;
      padding-block: .5rem 1.2rem;
    }
    .work-surface.paired {
      min-width: 17rem;
      min-height: 13rem;
      container-type: size;
      /* Leave the outer fifth on each side clear for foam and controls. */
      --comparison-glass-max: min(23cqw, 30cqh, 150px);
      --comparison-glass-preferred: 23cqw;
      /* A caption can be wider than its glass here. Give both captions
         two lines so differently sized names leave the bases level. */
      --comparison-label-width: min(38cqw, 12rem);
      --comparison-label-height: 2lh;
    }
  }
  /* The suggestion button normally floats over the right corner. Here
     that corner belongs to the second caption. Reserve a place for the
     button next to the tools, also while its suggestion sheet is open. */
  @container paired-bench (min-width: 0px) {
    .wall-controls { padding-inline-end: 9rem; }
    :global(.next-ideas:not(.open)) { top: .7rem; bottom: auto; right: .2rem; }
  }
  @container paired-bench (max-width: 36rem) {
    .wall-controls { padding-inline-end: 3.25rem; gap: 3px; }
    .wall-controls button { min-width: 44px; min-height: 44px; justify-content: center; padding-inline: 4px; }
    .tidy-toggle { font-size: 1.1rem; }
    .poster-copy, .tidy-label, :global(.next-ideas .ask span) { display: none; }
    :global(.next-ideas .ask) { width: 44px; justify-content: center; padding: 0; }
  }
  .bench-deck {
    position: absolute;
    inset: var(--deck-top, 24%) 0 0;
    z-index: 0;
    pointer-events: none;
    /* A plane seen from slightly above: a coloured far edge that carries the
       room, then a pale top under one soft light. The band above it is left
       alone so `.bench`'s own wall still shows through. */
    background:
      linear-gradient(to bottom,
        color-mix(in srgb, var(--deck-edge, var(--bench-top)) 72%, white 28%) 0 2px,
        var(--deck-edge, var(--bench-top)) 2px 6px,
        color-mix(in srgb, var(--shadow) 70%, transparent) 6px,
        transparent 20px),
      radial-gradient(ellipse 62% 46% at 50% 34%, color-mix(in srgb, var(--glass-shine) 34%, transparent), transparent),
      linear-gradient(to bottom,
        color-mix(in srgb, var(--deck-top-colour, var(--bench-top)) 82%, var(--surface)),
        var(--deck-top-colour, var(--bench-top)) 55%,
        color-mix(in srgb, var(--deck-front-colour, var(--bench-front)) 16%, var(--deck-top-colour, var(--bench-top))));
  }
  .zone-guides {
    position: absolute;
    inset: 0;
    display: grid;
    grid-template-columns: repeat(3, 1fr);
    gap: 0.45rem;
    pointer-events: none;
  }
  .work-zone {
    position: relative;
    min-width: 0;
    border: 1px dashed color-mix(in srgb, var(--edge) 62%, transparent);
    border-bottom: 0;
    border-radius: 16px 16px 0 0;
    background: linear-gradient(to bottom, color-mix(in srgb, var(--surface) 24%, transparent), transparent 62%);
    transition: border-color 150ms ease, background-color 150ms ease, box-shadow 150ms ease;
  }
  .work-zone > header {
    min-height: 2.7rem;
    display: flex;
    align-items: center;
    gap: 0.5rem;
    padding: 0.4rem 0.55rem;
    color: var(--dim);
  }
  .work-zone > header > span:nth-child(2) { min-width: 0; display: flex; flex-direction: column; }
  .work-zone > header strong {
    color: color-mix(in srgb, var(--ink) 74%, transparent);
    font-size: 0.64rem;
    font-weight: 700;
    letter-spacing: 0.1em;
    text-transform: uppercase;
  }
  .zone-icon {
    width: 1.75rem;
    height: 1.75rem;
    flex: none;
    display: grid;
    place-items: center;
    border-radius: 9px;
    color: var(--primary);
    background: color-mix(in srgb, var(--primary) 9%, var(--surface));
  }
  .work-zone[data-zone="react"] .zone-icon { color: var(--hot); background: color-mix(in srgb, var(--hot) 10%, var(--surface)); }
  .work-zone[data-zone="analyse"] .zone-icon { color: var(--instrument); background: color-mix(in srgb, var(--instrument) 10%, var(--surface)); }
  .zone-count {
    min-width: 1.35rem;
    margin-left: auto;
    padding: 0.1rem 0.3rem;
    border-radius: 999px;
    color: var(--dim);
    background: color-mix(in srgb, var(--surface-raised) 78%, transparent);
    font-size: 0.62rem;
    text-align: center;
  }
  .work-zone.drop-target {
    border-color: var(--success);
    background: color-mix(in srgb, var(--success) 7%, transparent);
    box-shadow: inset 0 0 0 2px color-mix(in srgb, var(--success) 15%, transparent);
  }
  .work-zone.drop-target.drop-invalid { border-color: var(--bad); background: color-mix(in srgb, var(--bad) 7%, transparent); box-shadow: inset 0 0 0 2px color-mix(in srgb, var(--bad) 15%, transparent); }
  .drop-callout {
    position: absolute;
    left: 50%;
    bottom: 0.65rem;
    z-index: 10;
    translate: -50% 0;
    padding: 0.2rem 0.55rem;
    border-radius: 999px;
    color: var(--on-accent);
    background: var(--success);
    font-size: 0.62rem;
    font-weight: 800;
    white-space: nowrap;
  }
  .drop-callout.invalid { background: var(--bad); }
  .vessel-position {
    position: absolute;
    z-index: 3;
    translate: -50% -50%;
    cursor: grab;
    touch-action: none;
    user-select: none;
    transition: opacity 140ms ease, transform 180ms ease;
  }
  .vessel-position:has(:global(.vessel.selected)) { z-index: 6; }
  .vessel-position:has(:global(.microscope-control[open])) { z-index: 7; }
  .vessel-position:active { cursor: grabbing; }
  .vessel-position.moving { opacity: 0.42; transform: scale(0.96); }
  .vessel-position.invalid-drop { opacity: .68; filter: drop-shadow(0 0 7px color-mix(in srgb, var(--bad) 72%, transparent)); }
  .apparatus-position {
    position: absolute;
    z-index: 5;
    width: 112px;
    translate: -50% -50%;
    cursor: grab;
    touch-action: none;
    user-select: none;
  }
  .apparatus-position:focus-visible {
    outline: 3px solid color-mix(in srgb, var(--primary) 72%, white);
    outline-offset: 4px;
    border-radius: 16px;
  }
  .apparatus-position:active { cursor: grabbing; }
  .apparatus-position.transient-apparatus { cursor: default; }
  .apparatus-position:has(:global(.centrifuge.spinning)) { z-index: 8; }
  .apparatus-position.moving { opacity: 0.62; }
  .apparatus-position.invalid-drop { opacity: .72; filter: drop-shadow(0 0 7px color-mix(in srgb, var(--bad) 72%, transparent)); }
  .apparatus-grip {
    position: absolute;
    z-index: 2;
    top: 0.34rem;
    right: 0.38rem;
    display: grid;
    width: 1.25rem;
    height: 1.25rem;
    place-items: center;
    border: 1px solid color-mix(in srgb, var(--instrument) 36%, var(--edge));
    border-radius: 7px;
    color: var(--instrument);
    background: color-mix(in srgb, var(--surface) 88%, var(--instrument));
    box-shadow: 0 2px 5px var(--shadow);
    font-size: 0.85rem;
    line-height: 1;
  }
  .apparatus-target-link {
    position: absolute;
    inset: 0;
    z-index: 2;
    width: 100%;
    height: 100%;
    overflow: visible;
    pointer-events: none;
  }
  .apparatus-target-link path {
    fill: none;
    stroke-linecap: round;
    vector-effect: non-scaling-stroke;
  }
  .apparatus-target-link .route-shadow {
    stroke: color-mix(in srgb, var(--surface) 88%, transparent);
    stroke-width: 6;
    opacity: .9;
  }
  .apparatus-target-link .route-line {
    stroke: color-mix(in srgb, var(--instrument) 72%, var(--edge-strong));
    stroke-width: 2.2;
    stroke-dasharray: 3 7;
    opacity: 0.72;
  }
  .apparatus-target-link.physical .route-line {
    stroke-dasharray: none;
    stroke-width: 3;
  }
  .apparatus-target-link circle {
    fill: var(--surface);
    stroke: var(--instrument);
    stroke-width: 2;
    vector-effect: non-scaling-stroke;
  }
  .apparatus-target-link.working .route-line { animation: route-pulse 0.75s linear infinite; }
  .apparatus-target-badge {
    position: absolute;
    z-index: 4;
    translate: -50% -50%;
    display: grid;
    min-width: 1.7rem;
    height: 1.25rem;
    padding: 0 .34rem;
    place-items: center;
    border: 2px solid var(--surface);
    border-radius: 999px;
    color: var(--surface);
    background: var(--instrument);
    box-shadow: 0 2px 6px var(--shadow);
    font: 850 .61rem/1 ui-monospace, SFMono-Regular, Menlo, monospace;
    pointer-events: none;
  }
  .connection-port {
    position: absolute;
    top: 52%;
    z-index: 4;
    width: 11px;
    height: 11px;
    border: 2px solid var(--surface);
    border-radius: 50%;
    background: var(--instrument);
    box-shadow: 0 0 0 1px var(--edge-strong), 0 2px 5px var(--shadow);
    /* At rest they are nobody's: glass is clear now, and a neighbour's port
       showed through it as if it were in the liquid. */
    opacity: 0;
    transition: opacity 140ms ease, transform 140ms ease;
  }
  .port-in { left: -4px; }
  .port-out { right: -4px; }
  .vessel-position:hover .connection-port,
  .vessel-position:has(:global(.vessel.selected)) .connection-port { opacity: 1; transform: scale(1.12); }
  /* Keep the receiving rim clear of handles while the other glass passes. */
  .vessel-position:has(:global(.vessel.aloft), :global(.vessel.receiving)) .connection-port,
  .vessel-position:has(:global(.vessel.aloft), :global(.vessel.receiving)) .placement-controls:not(:focus-within) {
    opacity: 0;
    pointer-events: none;
  }
  .placement-controls {
    position: absolute;
    z-index: 8;
    top: -0.65rem;
    right: -0.55rem;
    display: flex;
    align-items: center;
    gap: 0.1rem;
    padding: 0.14rem;
    border: 1px solid var(--edge);
    border-radius: 999px;
    background: var(--surface);
    box-shadow: 0 5px 14px var(--shadow);
  }
  .placement-toggle {
    /* The whole point: one target instead of five across the glass. */
    min-width: 2rem;
    font-size: 1rem;
    line-height: 1;
  }
  .placement-controls button {
    width: 22px;
    height: 22px;
    border: 0;
    border-radius: 50%;
    color: var(--on-accent);
    background: var(--primary);
    cursor: pointer;
    font-size: 0.7rem;
    line-height: 1;
  }
  @keyframes route-pulse { to { stroke-dashoffset: -10; } }
  .placement-controls button:disabled { opacity: 0.25; cursor: default; }
  .placement-controls .remove { color: var(--bad); background: color-mix(in srgb, var(--bad) 10%, var(--surface)); }
  .move-status { position: absolute; width: 1px; height: 1px; overflow: hidden; clip-path: inset(50%); }
  @media (max-width: 780px) {
    .poster-copy { display: none; }
    .wall-poster, .wall-cabinet, .wall-safety { max-width: none; padding-inline: 0.4rem; }
    .briefing-copy small, .briefing-progress small { display: none; }
  }
  .empty {
    color: var(--dim);
    align-self: center;
  }
  @media (max-height: 680px) {
    .bench { padding-top: 2.7rem; }
  }
  @media (prefers-reduced-motion: reduce) {
    .apparatus-target-link.working .route-line { animation: none; }
  }
</style>
