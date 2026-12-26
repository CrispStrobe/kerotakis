<script module lang="ts">
  /** Drawn region in viewBox units: the glass, and room above it for what falls in. */
  export const LIQUID_X = -12;
  export const LIQUID_Y = -34;
  export const LIQUID_W = 124;
  export const LIQUID_H = 168;
  const MAX_SCALE = 4;
</script>

<script lang="ts">
  /**
   * The liquid while it is moving (GUI-137): poured out, poured in, added,
   * stirred, or changing colour. At rest this canvas is empty and the SVG
   * is the picture; the SVG also keeps every number and label throughout.
   *
   * It starts at the state the engine had and stops at the state the engine
   * has. `liquidMotion.ts` decides what is there, `liquidDraw.ts` paints it.
   */
  import { untrack } from "svelte";
  import type { Glassware } from "../glassware";
  import { drawLiquid, MixImage, type LiquidLook } from "../fx/liquidDraw";
  import { LiquidMotion, type Addition, type PourRun, type StirOrder, type Waterline } from "../fx/liquidMotion";
  import { liquidState, type LiquidState } from "../fx/liquidState";
  import type { SceneVessel } from "../host/EngineHost";
  import type { Effect } from "../magnitudes";

  let {
    vessel,
    geometry,
    effects,
    pourOut = [],
    pourIn = [],
    waterline,
    onphase,
  }: {
    vessel: SceneVessel;
    geometry: Glassware;
    effects: Effect[];
    pourOut?: PourRun[];
    pourIn?: PourRun[];
    /** Kept at the drawn surface, for what floats on it. */
    waterline?: Waterline;
    /** Whether this layer is painting, whether the glass is being carried, and
     *  which of the pours into it have arrived. */
    onphase?: (phase: { live: boolean; aloft: boolean; landed: string[] }) => void;
  } = $props();

  let canvas: HTMLCanvasElement | undefined = $state();
  let live = $state(false);
  let motion: LiquidMotion | null = null;
  let builtFor: Glassware | null = null;
  let look: LiquidLook | null = null;
  const image = new MixImage();
  let raf = 0;
  let phase = "";
  let seen = -Infinity;
  let relief = 0;
  let slow = 0;
  let last = 0;

  const still = typeof matchMedia === "undefined" ? null : matchMedia("(prefers-reduced-motion: reduce)");

  function readLook(): LiquidLook {
    const style = getComputedStyle(canvas!);
    const probe = canvas!.ownerDocument.createElement("canvas").getContext("2d")!;
    // A context resolves whatever colour syntax the theme uses into one.
    const token = (name: string): string => {
      probe.fillStyle = style.getPropertyValue(name).trim();
      return String(probe.fillStyle);
    };
    return {
      edge: token("--liquid-edge"), shine: token("--glass-shine"), line: token("--glass-line"),
      specular: token("--glass-specular"), depth: token("--glass-depth"),
      surface: token("--surface"),
      wall: token("--glass-wall"), core: token("--glass-core"),
    };
  }

  function report(now: { live: boolean; aloft: boolean; landed: string[] }): void {
    const key = `${now.live}${now.aloft}${now.landed.join()}`;
    if (key === phase) return;
    phase = key;
    live = now.live;
    onphase?.(now);
  }

  function rest(): void {
    canvas?.getContext("2d")?.clearRect(0, 0, canvas.width, canvas.height);
    look = null;
    last = 0;
    if (waterline) waterline.y = null;
    report({ live: false, aloft: false, landed: pourIn.map((run) => run.id) });
  }

  function frame(at: number): void {
    raf = 0;
    if (!canvas || !motion) return;
    if (still?.matches) { motion = null; rest(); return; }
    const picture = motion.frame(at);
    const context = canvas.getContext("2d");
    const width = canvas.clientWidth;
    if (!picture || !context || width <= 0) { rest(); return; }
    const ratio = Math.min(2, globalThis.devicePixelRatio || 1);
    const scale = Math.max(1, Math.round(Math.min(MAX_SCALE, (width / LIQUID_W) * ratio) * 0.8 ** relief * 8) / 8);
    const w = Math.round(LIQUID_W * scale);
    const h = Math.round(LIQUID_H * scale);
    if (canvas.width !== w || canvas.height !== h) { canvas.width = w; canvas.height = h; }
    look ??= readLook();
    if (waterline) waterline.y = picture.aloft ? null : picture.surfaceY;
    context.setTransform(1, 0, 0, 1, 0, 0);
    context.clearRect(0, 0, w, h);
    context.setTransform(scale, 0, 0, scale, -LIQUID_X * scale, -LIQUID_Y * scale);
    drawLiquid(context, geometry, picture, look, image);
    report({ live: true, aloft: picture.aloft, landed: picture.landed });
    // Late frames cost sharpness before they cost smoothness.
    const gap = last === 0 ? 16 : at - last;
    last = at;
    slow = gap > 30 && gap < 250 ? slow + 1 : Math.max(0, slow - 0.25);
    if (slow > 8 && relief < 3) { slow = 0; relief += 1; motion.economy = true; }
    schedule();
  }

  function schedule(): void {
    if (raf || typeof requestAnimationFrame === "undefined") return;
    raf = requestAnimationFrame(frame);
  }

  /** The glass itself changed, or this is the first look at it. */
  function build(state: LiquidState): LiquidMotion {
    if (!motion || builtFor !== geometry) {
      motion = new LiquidMotion(geometry, vessel.id + 1, state);
      builtFor = geometry;
      motion.economy = relief > 0;
    }
    return motion;
  }

  $effect(() => {
    const next = liquidState(vessel);
    const [out, ins, all] = [pourOut, pourIn, effects];
    untrack(() => {
      if (typeof requestAnimationFrame === "undefined") return;
      const now = performance.now();
      const first = !motion || builtFor !== geometry;
      const engine = build(next);
      if (still?.matches) {
        cancelAnimationFrame(raf);
        raf = 0;
        motion = null;
        rest();
        return;
      }
      const fresh = all.filter((effect) => effect.at > seen && Date.now() - effect.at < 2500);
      engine.pourOut(out);
      engine.pourIn(ins);
      const additions: Addition[] = fresh.flatMap((effect) => effect.addition ? [{
        at: effect.at, phase: effect.addition.phase, colour: effect.addition.colour ?? null, magnitude: effect.magnitude,
      }] : []);
      engine.setState(next, now, first ? [] : additions, fresh.some((effect) => effect.kind === "dissolve"));
      for (const effect of fresh) {
        if (!effect.stir) continue;
        engine.stir({
          at: effect.at, start: now, durationMs: effect.durationMs ?? 2200,
          rpm: effect.stir.rpm, barLengthM: effect.stir.barLengthM, tipSpeedMS: effect.stir.tipSpeedMS, magnitude: effect.magnitude,
        });
      }
      // Now, not next frame: the drawing under this layer has already moved on.
      if (!raf) frame(now);
    });
  });

  // An addition is spent on the state it brought, which may arrive after it.
  let settled: LiquidState | null = null;
  $effect(() => {
    const next = liquidState(vessel);
    untrack(() => {
      if (settled && JSON.stringify(settled) !== JSON.stringify(next)) seen = Math.max(seen, ...effects.map((effect) => effect.at));
      settled = next;
    });
  });

  $effect(() => () => {
    cancelAnimationFrame(raf);
    raf = 0;
  });
</script>

<canvas
  bind:this={canvas}
  width="1"
  height="1"
  aria-hidden="true"
  data-liquid-motion={live ? "live" : "rest"}
></canvas>

<style>
  /* Percent margins resolve against WIDTH, which keeps the canvas registered
     to the 100-unit-wide drawing at every size without measuring anything. */
  canvas {
    position: absolute;
    z-index: -1;
    left: -12%;
    top: 0;
    margin-top: -34%;
    width: 124%;
    aspect-ratio: 124 / 168;
    pointer-events: none;
  }
</style>
