<script lang="ts">
  /**
   * The hand and the stream of one pour (GUI-137). It lifts the source glass,
   * holds its lip over the target, turns it as far as the liquid left in it
   * needs, and sets it back. The two vessels draw their own liquid from the
   * same `PourRun` and the same clock, so nothing here has to tell them.
   */
  import { onMount } from "svelte";
  import { glassFor } from "../glassware";
  import { liquidOpacity } from "../fx/liquidMix";
  import type { PourRun } from "../fx/liquidMotion";
  import { CARRY_MS, fallMs, pourRoute, stream } from "../fx/pourMotion";

  let { run, targetKind, onover }: {
    run: PourRun;
    targetKind: string;
    /** The glass is back on the bench, or there is no glass to carry. */
    onover: () => void;
  } = $props();

  let marker: HTMLSpanElement;
  let body: SVGPathElement | undefined = $state();
  let gleam: SVGPathElement | undefined = $state();
  let glint: SVGPathElement | undefined = $state();
  let film: SVGPathElement | undefined = $state();
  let origin = $state({ x: 0, y: 0, scale: 0 });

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
    const target = glassFor(targetKind);
    const surface = holder.closest(".work-surface");
    let raf = 0;
    let lifted = false;
    let route: ReturnType<typeof pourRoute> | undefined;
    let start: [number, number] = [0, 0];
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
      const lip = { x: s.left + run.plan.lip[0] * ks, y: s.top + run.plan.lip[1] * ks };
      start = [(lip.x - t.left) / kt, (lip.y - t.top) / kt];
      const clipY = ((surface?.getBoundingClientRect().top ?? b.top) - t.top) / kt;
      route = pourRoute(run.plan, target, start, ks / kt, run.surfaceY, clipY);
      run.lipAt = route.lipAt;
      run.travel = (run.lipAt.x - start[0]) * kt / ks;
      const at = { x: t.left + run.lipAt.x * kt, y: t.top + run.lipAt.y * kt };
      pivot = `${lip.x - box.left}px ${lip.y - box.top}px`;
      origin = { x: at.x - b.left + bench.scrollLeft, y: at.y - b.top + bench.scrollTop, scale: kt };
    };

    const frame = (now: number): void => {
      raf = 0;
      const ms = now - run.start;
      // It may have stood in line, and the bench may have moved meanwhile.
      if (ms >= 0 && !lifted) { lifted = true; measure(); }
      const drop = (run.surfaceAt?.(now) ?? run.surfaceY) - run.lipAt.y;
      const end = Math.max(run.plan.totalMs, CARRY_MS + run.plan.runMs + fallMs(drop));
      if (ms >= end || !sourceBtn.isConnected || !into.isConnected) { release(); onover(); return; }
      if (ms >= 0 && route) {
        const { x, y, angle } = route.frame(ms);
        sourceBtn.dataset.carriedBy = run.id;
        sourceBtn.style.transformOrigin = pivot;
        sourceBtn.style.transform = ms < run.plan.totalMs
          ? `translate(${((x - start[0]) * origin.scale).toFixed(2)}px, ${((y - start[1]) * origin.scale).toFixed(2)}px) rotate(${angle.toFixed(4)}rad)`
          : "";
        holder.style.zIndex = "7";
      }
      const points = ms > CARRY_MS ? stream(run.plan, ms, drop, run.contactDip) : [];
      const side = (sign: number) => points.map((p) => `${(p.x + sign * p.half).toFixed(2)} ${p.y.toFixed(2)}`);
      const left = side(-1), right = side(1).reverse();
      const head = points.at(-1), tail = points[0];
      // Round a free tip. At the meniscus or the lip the ribbon meets
      // the surface flush. Two highlights travel at the parcel speed.
      const tip = head && head.y < drop - .001 ? `Q ${head.x} ${head.y + head.half} ` : "L ";
      const endCap = tail && tail.y > .001 ? ` Q ${tail.x} ${tail.y - tail.half} ${left[0]}` : "";
      body?.setAttribute("d", points.length ? `M ${left.join(" L ")} ${tip}${right.join(" L ")}${endCap} Z` : "");
      gleam?.setAttribute("d", points.length ? `M ${points.map((p) => `${(p.x - p.half * .42).toFixed(2)} ${p.y.toFixed(2)}`).join(" L ")}` : "");
      // Films ride material parcels. Use their time of release at the
      // lip so the bubbles accelerate and thin with the local stream.
      const bubbles = [];
      const foam = run.before.source.head;
      const coverage = foam ? Math.min(1, foam.volumeL / run.plan.beforeL * 3) : 0;
      const sheen = [];
      for (let i = 1; i < points.length; i++) {
        const p = points[i]!, prev = points[i - 1]!;
        const birth = ms - CARRY_MS - fallMs(p.y);
        if (coverage > 0 && p.half > .28) {
          const interval = 26 / Math.sqrt(coverage);
          const phase = birth / interval;
          if (Math.floor(phase) !== Math.floor((ms - CARRY_MS - fallMs(prev.y)) / interval)) {
            const r = Math.min(1.7, p.half * (.48 + .2 * Math.sin(phase * 2.4)));
            const x = p.x + .26 * p.half * Math.cos(phase * 4.1);
            bubbles.push(`M${x - r} ${p.y}a${r} ${r} 0 1 0 ${2 * r} 0a${r} ${r} 0 1 0 ${-2 * r} 0`);
          }
        }
        if (Math.sin(birth * .041) + .4 * Math.sin(birth * .073) > .3) {
          sheen.push(`M${prev.x + prev.half * .51} ${prev.y} L${p.x + p.half * .51} ${p.y}`);
        }
      }
      glint?.setAttribute("d", sheen.join(" "));
      film?.setAttribute("d", bubbles.join(" "));
      raf = requestAnimationFrame(frame);
    };

    const release = (): void => {
      cancelAnimationFrame(raf);
      // A following pour may already own the same glass on this frame.
      if (sourceBtn.dataset.carriedBy === run.id) {
        delete sourceBtn.dataset.carriedBy;
        sourceBtn.style.transform = "";
        sourceBtn.style.transformOrigin = "";
        holder.style.zIndex = "";
      }
      body?.setAttribute("d", "");
      gleam?.setAttribute("d", "");
      glint?.setAttribute("d", "");
      film?.setAttribute("d", "");
    };

    measure();
    const sizing = typeof ResizeObserver === "undefined" ? null : new ResizeObserver(measure);
    for (const element of [bench, surface, from, into]) if (element) sizing?.observe(element);
    window.addEventListener("resize", measure);
    raf = requestAnimationFrame(frame);
    return () => {
      sizing?.disconnect();
      window.removeEventListener("resize", measure);
      release();
    };
  });
</script>

<span class="marker" bind:this={marker}></span>
<svg class="pour-stage" aria-hidden="true" data-pour-from={run.source} data-pour-into={run.target} data-flow-ms={run.plan.runMs.toFixed(2)} data-flow-width={run.plan.width.toFixed(2)} data-air-pulses={run.plan.pulses?.cycles}>
  <g transform={`translate(${origin.x} ${origin.y}) scale(${origin.scale})`}>
    <path
      class="stream"
      bind:this={body}
      d=""
      fill={`rgb(${run.colour.join(" ")})`}
      fill-opacity={Math.max(0.42, liquidOpacity(run.colour)).toFixed(3)}
    />
    <path class="gleam" bind:this={gleam} d="" />
    <path class="gleam glint" bind:this={glint} d="" />
    {#if run.before.source.head}
      <path class="stream-film" bind:this={film} d="" stroke="var(--glass-shine)" stroke-width=".34"
        fill={`rgb(${run.before.source.head.colour.join(" ")})`} fill-opacity=".72" />
    {/if}
  </g>
</svg>

<style>
  .marker { position: absolute; inset: 0; pointer-events: none; }
  /* Over the glass on both sides: the stream leaves in front of one rim and
     goes in behind nothing the drawing could show. */
  .pour-stage { position: absolute; inset: 0; z-index: 8; width: 100%; height: 100%; overflow: visible; pointer-events: none; }
  .stream { stroke: var(--liquid-edge); stroke-width: 0.5; stroke-opacity: 0.4; stroke-linejoin: round; }
  .gleam { fill: none; stroke: var(--glass-shine); stroke-width: 0.7; stroke-opacity: 0.6; stroke-linecap: round; stroke-linejoin: round; }
  .glint { stroke-width: .54; stroke-opacity: .8; }
</style>
