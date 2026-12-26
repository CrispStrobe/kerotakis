<script module lang="ts">
  /**
   * Drawn region around the glass, in its own viewBox units. Foam and steam
   * leave the glass, so the canvas is twice as wide as the vessel.
   */
  export const FX_X = -50;
  export const FX_Y = -62;
  export const FX_W = 200;
  export const FX_H = 206;
  const MAX_SCALE = 5;
</script>

<script lang="ts">
  /**
   * The animated layer over one vessel: foam, gas, vapour, falling solid,
   * flame and a burst, simulated and shaded.
   *
   * It is a presentation of the SVG beneath it, not a replacement. The SVG
   * keeps every number, label and tooltip and is what a screen reader, a
   * reduced-motion reader, a browser without WebGL2 and the server render
   * all get. This component asks for those marks to be hidden (`onlive`)
   * only while it is actually painting their moving counterparts.
   *
   * Two canvases: one behind the SVG, so the foam inside the glass is seen
   * through the drawn glass, and one in front for what is outside it.
   */
  import type { Glassware } from "../glassware";
  import { pathToPolygon } from "../glassMask";
  import { FOAM_STEP_S, FoamSim } from "../fx/foamSim";
  import { VesselParticles } from "../fx/fxParticles";
  import type { FxPlan } from "../fx/fxPlan";
  import type { Waterline } from "../fx/liquidMotion";
  import { sharedFxRenderer, type FxRenderer, type FxView, type Rgb, type VapourLook } from "../fx/fxRenderer";
  import { profileFor } from "../fx/glassProfile";
  import { SpriteBatch } from "../fx/spriteBatch";

  let {
    plan,
    geometry,
    benchY,
    seed,
    waterline,
    onlive,
  }: {
    plan: FxPlan;
    geometry: Glassware;
    benchY: number;
    /** Stable per vessel, so a replay draws the same bubbles. */
    seed: number;
    /** Where the surface is drawn at this moment, while the level is moving. */
    waterline?: Waterline;
    /** True while the live layer is painting and the SVG marks may rest. */
    onlive?: (live: boolean) => void;
  } = $props();

  let back: HTMLCanvasElement | undefined = $state();
  let front: HTMLCanvasElement | undefined = $state();
  let live = $state(false);

  let foam: FoamSim | null = null;
  let particles: VesselParticles | null = null;
  let builtFor: Glassware | null = null;
  const batch = new SpriteBatch();
  let raf = 0;
  /** The plan with the surface where it is now; only its level ever differs. */
  let shown: FxPlan | null = null;
  let last = 0;
  let debt = 0;
  let onScreen = true;
  let stopped = false;
  /** Quality steps taken so far; each one costs a fifth of the resolution. */
  let relief = 0;
  let slowFrames = 0;
  let theme: { vapour: VapourLook; shade: Rgb } = { vapour: { lit: [1, 1, 1], dim: [0.6, 0.68, 0.74] }, shade: [0.7, 0.75, 0.8] };

  const motionQuery = typeof matchMedia === "undefined" ? null : matchMedia("(prefers-reduced-motion: reduce)");

  const setLive = (value: boolean): void => {
    if (live === value) return;
    live = value;
    onlive?.(value);
  };

  function readTheme(): void {
    if (!front) return;
    const probe = getComputedStyle(front).color.match(/[\d.]+/g)?.map(Number) ?? [20, 40, 60];
    // `color` is the theme's ink: dark ink means a light room.
    const lightRoom = (probe[0]! + probe[1]! + probe[2]!) / 3 < 128;
    theme = lightRoom
      ? { vapour: { lit: [1, 1, 1], dim: [0.55, 0.65, 0.73] }, shade: [0.66, 0.725, 0.79] }
      : { vapour: { lit: [0.93, 0.97, 1], dim: [0.50, 0.58, 0.67] }, shade: [0.56, 0.63, 0.71] };
  }

  function build(): void {
    if (builtFor === geometry && foam && particles) {
      foam.benchY = benchY;
      particles.benchY = benchY;
      return;
    }
    const glass = profileFor(geometry);
    foam = new FoamSim(glass, benchY, seed);
    particles = new VesselParticles(glass, benchY, seed);
    builtFor = geometry;
  }

  function wanted(): boolean {
    return Boolean(plan.foam || plan.gas.length || plan.vapour || plan.grains.length || plan.flame || plan.burst);
  }

  function scale(): number {
    const width = front?.clientWidth ?? 0;
    if (width <= 0) return 0;
    const ratio = Math.min(2, globalThis.devicePixelRatio || 1);
    const full = Math.min(MAX_SCALE, (width / FX_W) * ratio);
    // Snapped, so a one-pixel reflow does not reallocate two canvases.
    return Math.max(0.75, Math.round(full * 0.8 ** relief * 8) / 8);
  }

  function clear(): void {
    for (const canvas of [back, front]) canvas?.getContext("2d")?.clearRect(0, 0, canvas.width, canvas.height);
  }

  /** The box around what moves, snapped to whole pixels. */
  function boxed(minX: number, minY: number, maxX: number, maxY: number, s: number): FxView | null {
    const x0 = Math.floor(Math.max(0, minX - FX_X) * s);
    const y0 = Math.floor(Math.max(0, minY - FX_Y) * s);
    const x1 = Math.ceil(Math.min(FX_W, maxX - FX_X) * s);
    const y1 = Math.ceil(Math.min(FX_H, maxY - FX_Y) * s);
    if (x1 <= x0 || y1 <= y0) return null;
    return { x: FX_X + x0 / s, y: FX_Y + y0 / s, width: (x1 - x0) / s, height: (y1 - y0) / s, scale: s };
  }

  /** Clip to the glass's interior, or to everything but it. */
  function clipGlass(context: CanvasRenderingContext2D, s: number, interior: boolean): void {
    context.beginPath();
    pathToPolygon(geometry.inner).forEach(([x, y], index) => {
      const px = (x - FX_X) * s;
      const py = (y - FX_Y) * s;
      if (index === 0) context.moveTo(px, py);
      else context.lineTo(px, py);
    });
    context.closePath();
    if (!interior) context.rect(0, 0, context.canvas.width, context.canvas.height);
    context.clip("evenodd");
  }

  function paint(renderer: FxRenderer): boolean {
    const s = scale();
    if (!back || !front || !foam || !particles || s <= 0) return false;
    const width = Math.round(FX_W * s);
    const height = Math.round(FX_H * s);
    for (const canvas of [back, front]) {
      if (canvas.width !== width || canvas.height !== height) {
        canvas.width = width;
        canvas.height = height;
      }
    }
    const behind = back.getContext("2d");
    const ahead = front.getContext("2d");
    if (!behind || !ahead) return false;
    clear();
    if (foam.count > 0) {
      let [minX, minY, maxX, maxY] = [Infinity, Infinity, -Infinity, -Infinity];
      for (let i = 0; i < foam.count; i += 1) {
        minX = Math.min(minX, foam.x[i]!);
        maxX = Math.max(maxX, foam.x[i]!);
        minY = Math.min(minY, foam.y[i]!);
        maxY = Math.max(maxY, foam.y[i]!);
      }
      const view = boxed(minX - 6, minY - 6, maxX + 6, maxY + 6, s);
      if (view) {
        renderer.drawFoam(foam, view, { tint: plan.foam?.tint ?? lastTint, age: plan.foam?.age ?? 1, benchY }, theme.shade);
        if (renderer.lost) return false;
        for (const [context, interior] of [[behind, true], [ahead, false]] as const) {
          // A sub-rim head is entirely behind the glass. Clip even soft
          // highlights and density fringes to the silhouette.
          if (!interior && !plan.foam?.spillArea) continue;
          context.save();
          clipGlass(context, s, interior);
          renderer.blit(context, view, FX_X, FX_Y);
          context.restore();
        }
      }
    }
    for (const interior of [true, false]) {
      batch.clear();
      if (interior) particles.drawInside(batch, shown ?? plan);
      else particles.drawOutside(batch, shown ?? plan);
      const view = batch.count > 0 ? boxed(batch.minX, batch.minY, batch.maxX, batch.maxY, s) : null;
      if (!view) continue;
      renderer.drawSprites(batch, view, particles.time, theme.vapour);
      if (renderer.lost) return false;
      ahead.save();
      if (interior) clipGlass(ahead, s, true);
      renderer.blit(ahead, view, FX_X, FX_Y);
      ahead.restore();
    }
    return true;
  }
  let lastTint: Rgb = [0.96, 0.96, 0.96];

  function frame(now: number): void {
    raf = 0;
    if (stopped || !onScreen) return;
    const renderer = sharedFxRenderer();
    if (!renderer || motionQuery?.matches) {
      clear();
      setLive(false);
      return;
    }
    build();
    const gap = last === 0 ? 16.7 : now - last;
    last = now;
    debt = Math.min(0.05, debt + gap / 1000);
    const level = waterline?.y ?? plan.surfaceY;
    shown = level === plan.surfaceY ? plan : { ...plan, surfaceY: Math.min(level, plan.floorY) };
    if (plan.foam) {
      foam = foam!.forReplay(plan.foam.replay);
      foam.setTarget({ ...plan.foam, surfaceY: shown.surfaceY });
      lastTint = plan.foam.tint;
    } else if (foam!.count > 0) {
      foam!.setTarget({ surfaceY: shown.surfaceY, insideArea: 0, spillArea: 0, riseSeconds: 0.35, age: 1 });
    }
    const started = performance.now();
    while (debt >= FOAM_STEP_S) {
      debt -= FOAM_STEP_S;
      if (!foam!.settled) foam!.step(FOAM_STEP_S);
      particles!.step(shown, FOAM_STEP_S);
    }
    let painted = false;
    try { painted = paint(renderer); } catch { painted = false; }
    if (!painted) {
      clear();
      setLive(false);
      if (!renderer.lost) return;
    } else setLive(true);

    // The governor: shed resolution when the work itself runs long, and hand
    // back to the SVG when even the coarse picture is too much for the host.
    // Drawing is asynchronous, so a GPU that cannot keep up shows only as late
    // frames; those may cost resolution but, having other possible causes,
    // never the layer itself.
    const heavy = performance.now() - started > 22;
    const late = gap > 30 && gap < 250;
    slowFrames = heavy || late ? slowFrames + 1 : Math.max(0, slowFrames - 0.25);
    if (slowFrames > 8) {
      slowFrames = 0;
      if (!heavy && relief >= 3) { schedule(); return; }
      relief += 1;
      if (relief > 4) { stopped = true; clear(); setLive(false); return; }
    }
    if (busy()) schedule();
    else if (foam!.count === 0) { clear(); setLive(false); last = 0; }
    else last = 0;
  }

  /** Anything still moving, or still being ordered to move. */
  function busy(): boolean {
    return plan.gas.length > 0 || plan.vapour !== null || plan.flame !== null
      || !particles!.idle || !foam!.settled
      || (foam!.count > 0 && shown?.surfaceY !== plan.surfaceY);
  }

  function schedule(): void {
    if (raf || stopped || typeof requestAnimationFrame === "undefined") return;
    raf = requestAnimationFrame(frame);
  }

  // A new plan is the only thing that starts the clock. Standing foam that
  // has settled is one still picture and costs nothing until it changes.
  $effect(() => {
    void plan;
    void geometry;
    void benchY;
    if (wanted() || (foam && foam.count > 0) || live) schedule();
  });

  $effect(() => {
    if (!front) return;
    readTheme();
    const cleanups: (() => void)[] = [];
    if (typeof IntersectionObserver !== "undefined") {
      const seen = new IntersectionObserver((entries) => {
        onScreen = entries[entries.length - 1]!.isIntersecting;
        last = 0;
        if (onScreen) schedule();
      });
      seen.observe(front);
      cleanups.push(() => seen.disconnect());
    }
    if (typeof ResizeObserver !== "undefined") {
      const sized = new ResizeObserver(() => { if (live) schedule(); });
      sized.observe(front);
      cleanups.push(() => sized.disconnect());
    }
    if (typeof MutationObserver !== "undefined") {
      const themed = new MutationObserver(() => { readTheme(); if (live) schedule(); });
      themed.observe(document.documentElement, { attributes: true, attributeFilter: ["class", "data-theme", "style"] });
      cleanups.push(() => themed.disconnect());
    }
    const onmotion = (): void => { last = 0; schedule(); };
    motionQuery?.addEventListener?.("change", onmotion);
    cleanups.push(() => motionQuery?.removeEventListener?.("change", onmotion));
    return () => {
      cleanups.forEach((cleanup) => cleanup());
      cancelAnimationFrame(raf);
      raf = 0;
    };
  });
</script>

<canvas class="behind" bind:this={back} width="1" height="1" aria-hidden="true"></canvas>
<canvas
  class="ahead"
  bind:this={front}
  width="1"
  height="1"
  aria-hidden="true"
  data-visual-backend={live ? "webgl2" : "svg"}
  data-foam-inside-area={plan.foam?.insideArea.toFixed(1)}
  data-foam-exit-speed={plan.foam?.exitSpeed?.toFixed(2)}
  data-foam-spill-area={plan.foam?.spillArea.toFixed(1)}
  data-gas-bubbles-per-second={plan.gas.reduce((sum, source) => sum + source.perSecond, 0).toFixed(1)}
  data-vapour-puffs-per-second={plan.vapour?.perSecond.toFixed(1)}
  data-flame-height={plan.flame?.height.toFixed(1)}
></canvas>

<style>
  /* Percent margins resolve against WIDTH, so the canvas stays registered to
     the 100-unit-wide drawing at every size without measuring anything. */
  canvas {
    position: absolute;
    left: -50%;
    top: 0;
    margin-top: -62%;
    width: 200%;
    aspect-ratio: 200 / 206;
    pointer-events: none;
    color: var(--ink);
  }
  .behind { z-index: -1; }
  .ahead { z-index: 1; }
</style>
