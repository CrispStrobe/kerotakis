<script lang="ts">
  /**
   * The hand and the stream of one pour (GUI-137). It lifts the source glass,
   * holds its lip over the target, turns it as far as the liquid left in it
   * needs, and sets it back. The two vessels draw their own liquid from the
   * same `PourRun` and the same clock, so nothing here has to tell them.
   */
  import { onMount } from "svelte";
  import { KINDS } from "../glassware";
  import { profileFor } from "../fx/glassProfile";
  import { liquidOpacity } from "../fx/liquidMix";
  import type { PourRun } from "../fx/liquidMotion";
  import { CARRY_MS, carried, drift, fallMs, smooth, stream, tilt } from "../fx/pourMotion";

  let { run, targetKind, onover }: {
    run: PourRun;
    targetKind: string;
    /** The glass is back on the bench, or there is no glass to carry. */
    onover: () => void;
  } = $props();

  let marker: HTMLSpanElement;
  let body: SVGPathElement | undefined = $state();
  let gleam: SVGPathElement | undefined = $state();
  let origin = $state({ x: 0, y: 0, scale: 0 });

  /** Units between the lip and the target's rim. */
  const CLEAR = 9;

  onMount(() => {
    const bench = marker.closest<HTMLElement>(".bench");
    const sourceBtn = bench?.querySelector<HTMLElement>(`[data-vessel-id="${run.source}"] .glassbtn`);
    const from = sourceBtn?.querySelector("svg");
    const into = bench?.querySelector(`[data-vessel-id="${run.target}"] .glassbtn > svg`);
    const holder = sourceBtn?.closest<HTMLElement>(".vessel-position");
    if (!bench || !sourceBtn || !from || !into || !holder) {
      const gone = setTimeout(onover);
      return () => clearTimeout(gone);
    }
    const glass = profileFor(KINDS[targetKind] ?? KINDS.beaker!);
    const mouth = glass.rimRight - glass.rimLeft;
    let raf = 0;
    let lifted = false;
    let move = { x: 0, y: 0 };
    let pivot = "";
    const intoBtn = into.closest<HTMLElement>(".glassbtn");

    const measure = (): void => {
      // Where both stand on the bench, even if another pour is carrying one.
      const held = [sourceBtn, intoBtn].map((glass) => glass?.style.transform ?? "");
      sourceBtn.style.transform = "";
      if (intoBtn) intoBtn.style.transform = "";
      const b = bench.getBoundingClientRect();
      const s = from.getBoundingClientRect();
      const t = into.getBoundingClientRect();
      const box = sourceBtn.getBoundingClientRect();
      sourceBtn.style.transform = held[0]!;
      if (intoBtn) intoBtn.style.transform = held[1]!;
      const ks = s.width / 100;
      const kt = t.width / 100;
      if (!(ks > 0 && kt > 0)) return;
      const lipY = glass.rimY - CLEAR;
      // Aimed so that the stream, which drifts as it falls, lands near the
      // middle and clears both sides of a narrow mouth on the way in.
      const lean = Math.min(drift(run.surfaceY - lipY), mouth * 0.22);
      run.lipAt = { x: (glass.rimLeft + glass.rimRight) / 2 - run.plan.side * lean, y: lipY };
      const at = { x: t.left + run.lipAt.x * kt, y: t.top + run.lipAt.y * kt };
      const lip = { x: s.left + run.plan.lip[0] * ks, y: s.top + run.plan.lip[1] * ks };
      move = { x: at.x - lip.x, y: at.y - lip.y };
      run.travel = move.x / ks;
      pivot = `${lip.x - box.left}px ${lip.y - box.top}px`;
      origin = { x: at.x - b.left + bench.scrollLeft, y: at.y - b.top + bench.scrollTop, scale: kt };
    };

    const frame = (now: number): void => {
      raf = 0;
      const ms = now - run.start;
      const drop = run.surfaceY - run.lipAt.y;
      if (ms >= run.plan.totalMs + fallMs(drop) || !sourceBtn.isConnected) { release(); onover(); return; }
      if (ms >= 0) {
        // It may have stood in line, and the bench may have moved meanwhile.
        if (!lifted) { lifted = true; measure(); }
        const over = carried(run.plan, ms);
        // Up before across, and down after it, as a hand would.
        const up = smooth(Math.min(1, over * 1.35));
        const hop = -10 * Math.sin(Math.PI * Math.min(1, over)) * (origin.scale || 1);
        // Every frame, because an earlier pour of this glass clears it on leaving.
        sourceBtn.style.transformOrigin = pivot;
        sourceBtn.style.transform = ms < run.plan.totalMs
          ? `translate(${(move.x * over).toFixed(2)}px, ${(move.y * up + hop).toFixed(2)}px) rotate(${tilt(run.plan, ms).toFixed(4)}rad)`
          : "";
        holder.style.zIndex = "7";
      }
      const points = ms > CARRY_MS ? stream(run.plan, ms, drop) : [];
      const side = (sign: number) => points.map((p) => `${(p.x + sign * p.half).toFixed(2)} ${p.y.toFixed(2)}`);
      body?.setAttribute("d", points.length ? `M ${side(-1).join(" L ")} L ${side(1).reverse().join(" L ")} Z` : "");
      gleam?.setAttribute("d", points.length ? `M ${points.map((p) => `${(p.x - p.half * 0.35).toFixed(2)} ${p.y.toFixed(2)}`).join(" L ")}` : "");
      raf = requestAnimationFrame(frame);
    };

    const release = (): void => {
      cancelAnimationFrame(raf);
      if (!lifted) return;
      sourceBtn.style.transform = "";
      sourceBtn.style.transformOrigin = "";
      holder.style.zIndex = "";
      body?.setAttribute("d", "");
      gleam?.setAttribute("d", "");
    };

    measure();
    window.addEventListener("resize", measure);
    raf = requestAnimationFrame(frame);
    return () => {
      window.removeEventListener("resize", measure);
      release();
    };
  });
</script>

<span class="marker" bind:this={marker}></span>
<svg class="pour-stage" aria-hidden="true" data-pour-from={run.source} data-pour-into={run.target}>
  <g transform={`translate(${origin.x} ${origin.y}) scale(${origin.scale})`}>
    <path
      class="stream"
      bind:this={body}
      d=""
      fill={`rgb(${run.colour.join(" ")})`}
      fill-opacity={Math.max(0.42, liquidOpacity(run.colour)).toFixed(3)}
    />
    <path class="gleam" bind:this={gleam} d="" />
  </g>
</svg>

<style>
  .marker { position: absolute; inset: 0; pointer-events: none; }
  /* Over the glass on both sides: the stream leaves in front of one rim and
     goes in behind nothing the drawing could show. */
  .pour-stage { position: absolute; inset: 0; z-index: 8; width: 100%; height: 100%; overflow: visible; pointer-events: none; }
  .stream { stroke: var(--liquid-edge); stroke-width: 0.5; stroke-opacity: 0.4; stroke-linejoin: round; }
  .gleam { fill: none; stroke: var(--glass-shine); stroke-width: 0.7; stroke-opacity: 0.6; stroke-linecap: round; stroke-linejoin: round; }
</style>
