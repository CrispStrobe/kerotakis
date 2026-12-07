<script lang="ts">
  import { onMount, tick } from "svelte";
  import type { Effect } from "../magnitudes";
  import { t } from "../i18n.svelte";
  import { POUR_TILT_MS } from "../pour";

  let { effect: benchEffect, layoutKey = "", pourSide = 1 }: {
    effect: Effect;
    layoutKey?: string;
    pourSide?: number;
  } = $props();
  let marker: HTMLSpanElement;
  let path = $state("");
  let midpoint = $state({ x: 0, y: 0 });
  let streamPath = $state("");
  let impact = $state({ x: 0, y: 0 });
  let still = $state({ jacket: "", vapour: "", condensate: "", fall: "", columnX: 0, columnTop: 0, columnHeight: 0 });
  let visible = $state(true);
  const isPour = $derived(benchEffect.operation === "pour");
  const isDistillation = $derived(benchEffect.operation === "distil");
  const isFiltration = $derived(benchEffect.operation === "filter");
  const isDrain = $derived(benchEffect.operation === "drain");
  const playback = $derived((benchEffect.durationMs ?? 4000) / 1000);
  const packets = $derived(1 + Math.round(8 * benchEffect.magnitude));
  const arrowId = $derived(`pour-arrow-${benchEffect.at}-${benchEffect.source}-${benchEffect.target}`);
  const funnelId = $derived(`funnel-${benchEffect.at}-${benchEffect.source}-${benchEffect.target}`);
  let duration = $derived(
    `${Math.max(0.45, (benchEffect.durationMs ?? (1450 - benchEffect.magnitude * 650)) / 1000)}s`,
  );
  const residueMoles = $derived(
    benchEffect.filterResidue?.reduce((sum, solid) => sum + solid.moles, 0) ?? 0,
  );
  const dominantResidue = $derived(
    benchEffect.filterResidue?.reduce((dominant, solid) =>
      !dominant || solid.moles > dominant.moles ? solid : dominant, benchEffect.filterResidue[0]),
  );
  const residueLoad = $derived(Math.min(1, Math.log1p(residueMoles / .0001) / Math.log1p(.05 / .0001)));
  const filterGrains = $derived.by(() => {
    const solids = [...(benchEffect.filterResidue ?? [])].sort((a, b) => b.moles - a.moles);
    const count = residueMoles > 0 ? 1 + Math.round(11 * residueLoad) : 0;
    return Array.from({ length: count }, (_, i) => {
      let mark = residueMoles * (i + .5) / count;
      const solid = solids.find((item) => (mark -= item.moles) <= 0) ?? solids.at(-1);
      return { x: 8 + (i % 6) * 5.2, y: 7 + Math.floor(i / 6) * 2, colour: solid?.colour };
    });
  });
  const startC = $derived((benchEffect.distillation?.startK ?? 273.15) - 273.15);
  const endC = $derived((benchEffect.distillation?.endK ?? benchEffect.distillation?.startK ?? 273.15) - 273.15);
  const stageMarks = $derived(
    Array.from({ length: Math.min(8, Math.max(1, benchEffect.distillation?.stages ?? 1)) }),
  );
  const magneticMoles = $derived(
    benchEffect.magnetic?.attracted.reduce((sum, solid) => sum + solid.moles, 0) ?? 0,
  );

  // The cutaway is symmetric about its widest section. In either conical
  // half, the volume from the tip varies with the cube of the fill height.
  function funnelLevel(fraction: number) {
    return fraction <= .5 ? 36 - 16 * Math.cbrt(2 * fraction) : 4 + 16 * Math.cbrt(2 * (1 - fraction));
  }
  const drainFrames = $derived.by(() => {
    const lower = benchEffect.drain?.lowerVolumeL ?? 0;
    const upper = benchEffect.drain?.upperVolumeL ?? 0;
    if (!(lower + upper > 0)) return [];
    return Array.from({ length: 11 }, (_, i) => {
      const lowerFraction = .82 * lower / (lower + upper) * (1 - i / 10);
      const boundary = funnelLevel(lowerFraction);
      const top = funnelLevel(lowerFraction + .82 * upper / (lower + upper));
      return { boundary, top, upperHeight: boundary - top, lowerHeight: 36 - boundary };
    });
  });
  const drainStart = $derived(drainFrames[0]);
  const drainEnd = $derived(drainFrames.at(-1));

  function position() {
    const bench = marker?.closest<HTMLElement>(".bench");
    const sourceVessel = bench?.querySelector<HTMLElement>(`[data-vessel-id="${benchEffect.source}"]`);
    const targetVessel = bench?.querySelector<HTMLElement>(`[data-vessel-id="${benchEffect.target}"]`);
    const source = isDistillation ? sourceVessel?.querySelector("[data-pour-mouth]")
      : isPour ? sourceVessel?.querySelector(`[data-pour-lip="${pourSide}"]`)
      : sourceVessel?.closest(".vessel-position")?.querySelector('[data-port="out"]') ?? sourceVessel;
    const usesMouth = isPour || isDistillation || isFiltration || isDrain;
    const target = usesMouth ? targetVessel?.querySelector("[data-pour-mouth]")
      : targetVessel?.closest(".vessel-position")?.querySelector('[data-port="in"]') ?? targetVessel;
    if (!bench || !source || !target) {
      path = "";
      return;
    }
    const b = bench.getBoundingClientRect();
    const a = source.getBoundingClientRect();
    const z = target.getBoundingClientRect();
    const left = b.left + bench.clientLeft - bench.scrollLeft;
    const top = b.top + bench.clientTop - bench.scrollTop;
    const x1 = a.left + a.width / 2 - left;
    const y1 = a.top + a.height * (isPour || isDistillation ? 0.5 : 0.34) - top;
    const x2 = z.left + z.width / 2 - left;
    const y2 = z.top + z.height * (usesMouth ? 0.5 : 0.42) - top;
    const lift = Math.max(36, Math.abs(x2 - x1) * 0.22);
    midpoint = { x: (x1 + x2) / 2, y: Math.min(y1, y2) - lift };
    if (isFiltration || isDrain) {
      const surface = targetVessel?.querySelector("[data-pour-surface]")?.getBoundingClientRect();
      const bottom = surface ? Math.max(y2, surface.top + surface.height / 2 - top) : y2;
      const outletY = isDrain ? 53 : 32;
      midpoint = { x: x2, y: y2 - outletY - 9 };
      impact = { x: x2, y: bottom };
      path = `M ${x2} ${midpoint.y + outletY} V ${bottom}`;
      return;
    }
    if (isDistillation) {
      const surface = targetVessel?.querySelector("[data-pour-surface]")?.getBoundingClientRect();
      const head = Math.min(y1, y2) - Math.min(84, lift);
      const dx = x2 - x1;
      const inlet = { x: x1 + dx * .19, y: head + 2 };
      const outlet = { x: x1 + dx * .81, y: head + 22 };
      const jacket = `M ${inlet.x} ${inlet.y} L ${outlet.x} ${outlet.y}`;
      const spout = y2 - 9;
      const bottom = surface ? Math.max(y2, surface.top + surface.height / 2 - top) : y2;
      still = {
        jacket,
        vapour: `M ${x1} ${y1} V ${head + 7} Q ${x1} ${head} ${inlet.x} ${inlet.y} L ${midpoint.x} ${head + 12}`,
        condensate: `M ${midpoint.x} ${head + 12} L ${outlet.x} ${outlet.y} Q ${x2} ${outlet.y + 3} ${x2} ${spout}`,
        fall: `M ${x2} ${spout} V ${bottom}`,
        columnX: x1, columnTop: head + 7, columnHeight: y1 - head - 7,
      };
      impact = { x: x2, y: bottom };
      path = still.vapour + " " + still.condensate;
      return;
    }
    if (!isPour) {
      path = `M ${x1} ${y1} Q ${midpoint.x} ${midpoint.y} ${x2} ${y2}`;
      return;
    }

    const crest = Math.min(y1, y2) - Math.min(96, lift);
    path = `M ${x1} ${y1} C ${x1 + (x2 - x1) * .28} ${crest} ${x2} ${crest} ${x2} ${y2}`;
    const surface = targetVessel?.querySelector("[data-pour-surface]")?.getBoundingClientRect();
    if (surface && benchEffect.fluidColour && benchEffect.acceptedTransferFraction !== 0) {
      impact = { x: surface.left + surface.width / 2 - left, y: surface.top + surface.height / 2 - top };
      streamPath = `${path} L ${impact.x} ${impact.y}`;
    } else {
      streamPath = "";
    }
  }

  $effect(() => {
    // Reading this key makes the SVG reconnect whenever either vessel moves.
    layoutKey;
    pourSide;
    void tick().then(position);
  });

  onMount(() => {
    void tick().then(position);
    window.addEventListener("resize", position);
    const bench = marker?.closest<HTMLElement>(".bench");
    const observer = bench && typeof ResizeObserver !== "undefined"
      ? new ResizeObserver(position)
      : null;
    if (bench) observer?.observe(bench);
    const remaining = Math.max(0, (benchEffect.durationMs ?? 4000) - (Date.now() - benchEffect.at));
    const expiry = window.setTimeout(() => (visible = false), remaining);
    let frame = 0;
    if (isPour && !window.matchMedia("(prefers-reduced-motion: reduce)").matches) {
      const end = performance.now() + Math.min(POUR_TILT_MS + 50, remaining);
      const followMouth = (now: number) => {
        position();
        if (now < end) frame = requestAnimationFrame(followMouth);
      };
      frame = requestAnimationFrame(followMouth);
    }
    return () => {
      window.removeEventListener("resize", position);
      observer?.disconnect();
      window.clearTimeout(expiry);
      cancelAnimationFrame(frame);
    };
  });
</script>

<span class="marker" bind:this={marker}></span>
{#if path && visible}
  <svg class="bench-effect" class:distillation={isDistillation} class:filtration={isFiltration} class:draining={isDrain} aria-hidden="true" data-source={benchEffect.source} data-target={benchEffect.target}
    style={`--fluid:${benchEffect.fluidColour ?? "var(--cool)"}`}>
    {#if benchEffect.operation === "cell"}
      <path class="cable positive" d={path} />
      <path class="cable negative" d={path} transform="translate(0 8)" />
      <g class="meter" transform={`translate(${midpoint.x - 22} ${midpoint.y - 12})`}>
        <rect width="44" height="25" rx="7" />
        <path d="M 12 18 Q 22 5 32 18" /><circle cx="22" cy="17" r="2" />
      </g>
    {:else}
      {#if isPour}
        <defs>
          <marker id={arrowId} markerUnits="userSpaceOnUse" markerWidth="12" markerHeight="12"
            viewBox="0 0 12 12" refX="11" refY="6" orient="auto">
            <path class="pour-arrowhead" d="M 1 1 L 11 6 L 1 11 Z" />
          </marker>
        </defs>
      {:else if !isDistillation && !isFiltration && !isDrain}
        <path class="rig-line" d={path} />
      {/if}
      {#if benchEffect.operation === "magnet"}
        <g class="magnet-tool" transform={`translate(${midpoint.x - 16} ${midpoint.y - 18})`}>
          <path class="magnet-body" d="M 3 0 V 13 A 13 13 0 0 0 29 13 V 0 H 20 V 13 A 4 4 0 0 1 12 13 V 0 Z" />
          <path class="magnet-pole north" d="M 3 0 H 12 V 6 H 3 Z" />
          <path class="magnet-pole south" d="M 20 0 H 29 V 6 H 20 Z" />
          <text x="7.5" y="4.6" text-anchor="middle">N</text>
          <text x="24.5" y="4.6" text-anchor="middle">S</text>
          {#if magneticMoles > 0}
            <text class="magnetic-reading" x="16" y="32" text-anchor="middle">{(magneticMoles * 1000).toPrecision(2)} mmol</text>
          {:else}
            <text class="magnetic-reading empty" x="16" y="32" text-anchor="middle">{t("no magnetic solid")}</text>
          {/if}
        </g>
        {#each benchEffect.magnetic?.attracted ?? [] as solid, speciesIndex (solid.species)}
          {#each [0, 1, 2] as grain (grain)}
            <circle
              class="magnetic-grain"
              r={1.2 + benchEffect.magnitude * 1.4}
              fill={solid.colour}
              style={`--magnet-delay:${speciesIndex * .12 + grain * .09}s`}
            >
              <animateMotion dur={`${1.25 - benchEffect.magnitude * .45}s`} begin={`${speciesIndex * .12 + grain * .09}s`} path={path} fill="freeze" />
            </circle>
          {/each}
        {/each}
      {:else if benchEffect.operation === "extract"}
        <!-- GUI-131. A solvent extraction moved solutes between two
             vessels and drew nothing at all — the second gap GUI-129's
             guard recorded.

             It borrows the DRAIN's separating funnel rather than drawing
             one of its own. That was the first draft and it was wrong:
             the two operations use the same piece of glassware, and two
             pictures of one apparatus is how a bench stops being a bench.
             What an extraction adds is what an extraction IS — a solvent
             layer that did the taking, sized by how much it took; the
             stages, because "three small shake-outs beat one big one" is
             the whole lesson and the count is the only part of it a
             picture can carry; and the solutes crossing.

             Six ticks is the cap: past that they stop being countable and
             the number beside them is the honest answer. -->
        {@const extraction = benchEffect.extraction}
        {@const stages = Math.min(6, extraction?.stages ?? 1)}
        {@const taken = Math.max(0.08, benchEffect.magnitude)}
        <g
          class="separator extracting"
          transform={`translate(${midpoint.x - 15} ${midpoint.y - 15})`}
          style={`--lower:${benchEffect.fluidColour ?? "var(--cool)"};--upper:color-mix(in srgb, var(--fluid) 55%, white);--taken:${taken}`}
        >
          <path class="separator-stand" d="M 29 -7 V 38 M 24 38 H 34 M 20 4 H 29" />
          <path class="separator-glass" d="M 7 0 H 19 L 21 5 Q 26 16 13 28 Q 0 16 5 5 Z M 13 28 V 34" />
          <path class="upper-layer" d="M 4.5 8 Q 13 10 21.5 8 Q 23 16 18 21 H 8 Q 3 16 4.5 8 Z" />
          <path class="lower-layer" d="M 8 21 H 18 Q 16 25 13 28 Q 10 25 8 21 Z" />
          <path class="stopcock" d="M 8 32 H 18 M 13 30 V 35" />
          {#each Array.from({ length: stages }, (_, i) => i) as i (i)}
            <circle class="stage-tick" cx={30 + i * 4} cy="14" r="1.3" style={`--tick-delay:${(i * 0.14).toFixed(2)}s`} />
          {/each}
          <text class="stage-count" x="13" y="-4" text-anchor="middle">{t("{count}×", { count: extraction?.stages ?? 1 })}</text>
          <text x="13" y="50" text-anchor="middle">{t(extraction?.solvent ?? "")}</text>
        </g>
        {#each (extraction?.solutes ?? []).slice(0, 3) as solute, soluteIndex (solute.species)}
          <!-- One travelling mark per solute, sized by how much of IT the
               solvent actually took. A solute the rig left behind draws a
               small one, which is the finding rather than a failure. -->
          <circle
            class="extracted-mark"
            r={1 + Math.max(0, Math.min(1, solute.stagedEfficiency)) * 2.4}
          >
            <animateMotion
              dur={`${(1.4 - benchEffect.magnitude * 0.5).toFixed(2)}s`}
              begin={`${(soluteIndex * 0.22).toFixed(2)}s`}
              path={path}
              fill="freeze"
            />
          </circle>
        {/each}
      {:else if benchEffect.operation === "filter"}
        <g
          class="filter"
          class:loaded={residueMoles > 0}
          transform={`translate(${midpoint.x - 21} ${midpoint.y})`}
          data-filtrate-l={benchEffect.filtrateVolumeL}
          data-suspended-moles={residueMoles}
          style={`--residue:${dominantResidue?.colour ?? "var(--cloud)"};--residue-load:${residueLoad}`}
        >
          <path class="stand" d="M 51 -7 V 38 M 44 38 H 57 M 39 5 H 51" />
          <path d="M 0 0 H 42 L 24 20 V 32 H 18 V 20 Z" />
          <path class="filter-paper" d="M 4 4 H 38 L 22.5 18 H 19.5 Z" />
          <path class="filtrate-in-stem" d="M 21 18 V 32" />
          {#if residueMoles > 0}
            <path class="residue" d={`M 6 5 H 36 L 32 ${7 + 4 * residueLoad} Q 21 ${10 + 5 * residueLoad} 10 ${7 + 4 * residueLoad} Z`} />
            {#each filterGrains as grain, i (i)}
              <circle class="residue-grain" cx={grain.x} cy={grain.y}
                r={.7 + residueLoad * .65} style={`--grain-delay:${i * .066}s;--grain-colour:${grain.colour ?? "var(--residue)"}`} />
            {/each}
          {/if}
        </g>
        {#if (benchEffect.filtrateVolumeL ?? 0) > 0}
          {#each Array(packets) as _, i (i)}
            {@const start = .25 + i * (playback - .85) / packets}
            <circle class="filtrate-drop" r={1.6 + benchEffect.magnitude * 1.4} opacity="0">
              <animateMotion begin={`${start}s`} dur=".38s" calcMode="spline" keyTimes="0;1" keySplines=".5 0 1 .8" keyPoints="0;1" {path} />
              <animate attributeName="opacity" values="0;1;1;0" keyTimes="0;.05;.95;1" begin={`${start}s`} dur=".38s" />
            </circle>
          {/each}
          <ellipse class="transfer-ripple filter-ripple" cx={impact.x} cy={impact.y}
            rx={4 + 8 * benchEffect.magnitude} ry={1.6} style="--ripple-delay:.63s" />
        {/if}
      {:else if benchEffect.operation === "distil"}
        <g
          class="condenser"
          class:azeotropic={benchEffect.distillation?.azeotropic}
          data-cut-moles={benchEffect.distillation?.cutMoles}
          data-water-moles={benchEffect.distillation?.waterMoles}
          data-ethanol-moles={benchEffect.distillation?.ethanolMoles}
        >
          <path class="jacket" d={still.jacket} />
          <path class="jacket-water" d={still.jacket} />
          <path class="glass-tube" d={path} />
          <path class="vapour-route" d={still.vapour} />
          <path class="condensate-route" d={still.condensate} />
          <g transform={`translate(${still.columnX} ${still.columnTop})`}>
            <path class="column" d={`M -5 ${still.columnHeight} V 5 M 5 ${still.columnHeight} V 5 M 0 0 V -9`} />
            {#each stageMarks as _, i (i)}
              <path class="stage" d={`M -4 ${8 + (i + .5) * (still.columnHeight - 11) / stageMarks.length} H 4`} />
            {/each}
            <circle class="thermometer-bulb" cy="-9" r="2.7" />
          </g>
          {#each Array(packets) as _, i (i)}
            {@const delay = .1 + i * playback * .50 / packets}
            <circle class="still-vapour" r={1.6 + benchEffect.magnitude} opacity="0">
              <animateMotion begin={`${delay}s`} dur={`${playback * .22}s`} path={still.vapour} />
              <animate attributeName="opacity" values="0;1;1;0" keyTimes="0;.05;.95;1" begin={`${delay}s`} dur={`${playback * .22}s`} />
            </circle>
            <circle class="still-condensate" r={1.7 + benchEffect.magnitude} opacity="0">
              <animateMotion begin={`${delay + playback * .22}s`} dur={`${playback * .17}s`} path={still.condensate} />
              <animate attributeName="opacity" values="0;1;1;0" keyTimes="0;.05;.95;1" begin={`${delay + playback * .22}s`} dur={`${playback * .17}s`} />
            </circle>
            <circle class="still-drop" r={1.9 + benchEffect.magnitude} opacity="0">
              <animateMotion begin={`${delay + playback * .39}s`} dur={`${playback * .09}s`} calcMode="spline" keyTimes="0;1" keySplines=".5 0 1 .8" keyPoints="0;1" path={still.fall} />
              <animate attributeName="opacity" values="0;1;1;0" keyTimes="0;.05;.95;1" begin={`${delay + playback * .39}s`} dur={`${playback * .09}s`} />
            </circle>
          {/each}
          <ellipse class="transfer-ripple still-ripple" cx={impact.x} cy={impact.y}
            rx={4 + 8 * benchEffect.magnitude} ry={1.6} style:--ripple-delay={`${.1 + playback * .48}s`} />
          <text class="temperature" x={midpoint.x} y={still.columnTop - 14} text-anchor="middle">{startC.toFixed(1)}–{endC.toFixed(1)} °C</text>
          <text class="stages" x={still.columnX} y={still.columnTop - 15} text-anchor="middle">×{benchEffect.distillation?.stages ?? 1}</text>
          {#if (benchEffect.distillation?.energyKj ?? 0) > 0}
            <text class="energy" x={midpoint.x} y={still.columnTop + 29} text-anchor="middle">{benchEffect.distillation!.energyKj.toFixed(1)} kJ</text>
          {/if}
          {#if benchEffect.distillation?.azeotropic}
            <text class="azeotrope" x={midpoint.x} y={still.columnTop + 40} text-anchor="middle">{t("azeotrope")}</text>
          {/if}
        </g>
      {:else if isDrain && drainStart && drainEnd}
        {@const initial = drainStart}
        {@const final = drainEnd}
        {@const drainTime = playback - .76}
        <g class="separator drain-funnel"
          transform={`translate(${midpoint.x - 22} ${midpoint.y})`}
          data-lower-l={benchEffect.drain?.lowerVolumeL}
          data-upper-l={benchEffect.drain?.upperVolumeL}
          style={`--lower:${benchEffect.drain?.lowerColour ?? "var(--cool)"};--upper:${benchEffect.drain?.upperColour ?? "var(--surface)"};--drain-duration:${playback - .38}s`}
        >
          <defs><clipPath id={funnelId}><path d="M22 4 L42 20 L22 36 L2 20Z" /></clipPath></defs>
          <path class="separator-stand" d="M 52 0 V 54 M 46 54 H 59 M 32 12 H 52" />
          <path class="drain-glass" d="M18 -3 H26 V7 L42 20 L22 36 L2 20 L18 7Z M22 36 V53" />
          <g class="drain-motion" clip-path={`url(#${funnelId})`}>
            <rect class="lower-layer" x="2" y={initial.boundary} width="40" height={initial.lowerHeight}>
              <animate attributeName="y" values={drainFrames.map((frame) => frame.boundary).join(";")} begin=".25s" dur={`${drainTime}s`} fill="freeze" />
              <animate attributeName="height" values={drainFrames.map((frame) => frame.lowerHeight).join(";")} begin=".25s" dur={`${drainTime}s`} fill="freeze" />
            </rect>
            <rect class="upper-layer" x="2" y={initial.top} width="40" height={initial.upperHeight}>
              <animate attributeName="y" values={drainFrames.map((frame) => frame.top).join(";")} begin=".25s" dur={`${drainTime}s`} fill="freeze" />
              <animate attributeName="height" values={drainFrames.map((frame) => frame.upperHeight).join(";")} begin=".25s" dur={`${drainTime}s`} fill="freeze" />
            </rect>
            <rect class="drain-interface" x="2" y={initial.boundary} width="40" height="1">
              <animate attributeName="y" values={drainFrames.map((frame) => frame.boundary).join(";")} begin=".25s" dur={`${drainTime}s`} fill="freeze" />
            </rect>
          </g>
          <rect class="upper-layer drain-final" x="2" y={final.top} width="40" height={final.upperHeight} clip-path={`url(#${funnelId})`} />
          <path class="drain-outline" d="M18 -3 H26 V7 L42 20 L22 36 L2 20 L18 7Z" />
          <g transform="translate(22 43)"><path class="drain-valve" d="M -7 0 H7 M 0 -3 V3" /></g>
          <text class="drain-caption" x="22" y="-9" text-anchor="middle">{t(benchEffect.drain?.solvent ?? "")} · {((benchEffect.drain?.lowerVolumeL ?? 0) * 1000).toPrecision(3)} mL</text>
        </g>
        <path class="drain-flow" d={path} opacity="0" style:--drain-width={`${1.4 + benchEffect.magnitude * 2.8}px`}>
          <animate attributeName="opacity" values="0;1;1;0" keyTimes="0;.04;.94;1" begin=".25s" dur={`${drainTime}s`} />
        </path>
        <ellipse class="transfer-ripple drain-ripple" cx={impact.x} cy={impact.y}
          rx={4 + 8 * benchEffect.magnitude} ry={1.6} style="--ripple-delay:.33s" />
      {/if}
      {#if isPour}
        <path class="pour-direction" d={path} marker-end={`url(#${arrowId})`} />
        {#if streamPath}
          <g class="liquid-transfer" style={`--transfer-duration:${POUR_TILT_MS}ms;--transfer-width:${1.7 + benchEffect.magnitude * 3.4}px`}>
            <path class="transfer-ribbon" d={streamPath} pathLength="1" />
            <path class="transfer-highlight" d={streamPath} pathLength="1" />
            <g transform={`translate(${impact.x} ${impact.y})`}>
              <ellipse class="transfer-ripple" rx={4 + benchEffect.magnitude * 5} ry={1.2 + benchEffect.magnitude} />
              <ellipse class="transfer-ripple" rx={3 + benchEffect.magnitude * 4} ry={1 + benchEffect.magnitude} style="--ripple-delay:.76s" />
            </g>
          </g>
        {/if}
      {:else if benchEffect.operation !== "magnet" && !isDistillation && !isFiltration && !isDrain}
        <path class="pour-glow" d={path} pathLength="1" style={`--duration:${duration};--stream:${2 + benchEffect.magnitude * 5}px`} />
        <path class="pour-stream" d={path} pathLength="1" style={`--duration:${duration};--stream:${1 + benchEffect.magnitude * 2.5}px`} />
        <circle class="landing" r={6 + benchEffect.magnitude * 8}>
          <animateMotion dur={duration} path={path} fill="freeze" />
        </circle>
      {/if}
    {/if}
  </svg>
{/if}

<style>
  .marker { position: absolute; inset: 0; pointer-events: none; }
  .bench-effect { position: absolute; inset: 0; z-index: 5; width: 100%; height: 100%; overflow: visible; pointer-events: none; }
  .bench-effect.distillation, .bench-effect.filtration, .bench-effect.draining { z-index: 8; }
  .pour-glow, .pour-stream { fill: none; stroke-linecap: round; stroke-dasharray: 1; stroke-dashoffset: 1; animation: pour var(--duration) cubic-bezier(.2,.7,.25,1) forwards; }
  .pour-glow { stroke: color-mix(in srgb, var(--fluid) 65%, white); stroke-width: var(--stream); opacity: 0.32; filter: blur(3px); }
  .pour-stream { stroke: var(--fluid); stroke-width: var(--stream); opacity: 0.78; }
  .landing { fill: none; stroke: var(--fluid); stroke-width: 2; opacity: 0; animation: land var(--duration) ease-out forwards; }
  .rig-line { fill: none; stroke: var(--edge-strong); stroke-width: 5; stroke-linecap: round; opacity: .75; }
  .pour-direction { fill: none; stroke: var(--ink); stroke-width: 1.5; stroke-dasharray: 4 5; stroke-linecap: round; }
  .pour-arrowhead { fill: var(--ink); stroke: var(--surface); stroke-width: 1; }
  .transfer-ribbon, .transfer-highlight {
    fill: none;
    stroke-linecap: round;
    stroke-dasharray: 1;
    animation: transfer-flow var(--transfer-duration) linear both;
  }
  .transfer-ribbon { stroke: color-mix(in srgb, var(--fluid) 77%, var(--edge-strong)); stroke-width: var(--transfer-width); }
  .transfer-highlight { stroke: color-mix(in srgb, var(--fluid) 52%, white); stroke-width: calc(var(--transfer-width) * .43); opacity: .8; }
  .transfer-ripple {
    fill: none;
    stroke: color-mix(in srgb, var(--fluid) 45%, var(--ink));
    stroke-width: 1.2;
    transform-box: fill-box;
    transform-origin: center;
    animation: transfer-impact .62s ease-out var(--ripple-delay, .60s) both;
  }
  @keyframes transfer-flow {
    0%, 15% { stroke-dashoffset: 1; }
    42%, 65% { stroke-dashoffset: 0; }
    100% { stroke-dashoffset: -1; }
  }
  @keyframes transfer-impact {
    0% { opacity: 0; transform: scale(.2); }
    25% { opacity: .82; }
    100% { opacity: 0; transform: scale(1.3); }
  }
  .filter path { fill: color-mix(in srgb, var(--surface) 86%, var(--cool)); stroke: var(--edge-strong); stroke-width: 1.5; }
  .filter .stand { fill: none; stroke: var(--edge-strong); stroke-width: 1.8; stroke-linecap: round; }
  .filter .filter-paper { fill: var(--cloud); stroke-width: 1; }
  .filter .filtrate-in-stem { fill: none; stroke: color-mix(in srgb, var(--fluid) 60%, var(--cool)); stroke-width: 2; }
  .filtrate-drop { fill: color-mix(in srgb, var(--fluid) 76%, var(--cool)); stroke: var(--edge-strong); stroke-width: .65; }
  .filter .residue { fill: var(--residue); opacity: calc(.38 + var(--residue-load) * .55); stroke: color-mix(in srgb, var(--residue) 80%, var(--edge-strong)); stroke-width: .5; }
  .filter.loaded .residue { animation: settle-grain 1s ease-out both; }
  .filter .residue-grain { fill: var(--grain-colour); opacity: calc(.45 + var(--residue-load) * .45); }
  .filter.loaded .residue-grain { animation: settle-grain .55s ease-out both; animation-delay: var(--grain-delay); }
  /* GUI-131. An extraction borrows the drain's funnel and adds only what
     it adds. `--taken` is the best solute's staged efficiency, so the
     solvent layer's opacity IS how much that solvent got. */
  .separator.extracting .upper-layer { fill-opacity: calc(.3 + var(--taken) * .6); }
  .separator .stage-tick { fill: var(--primary); opacity: 0; animation: stage-land .4s ease-out var(--tick-delay) forwards; }
  .separator .stage-count { fill: var(--primary); }
  .extracted-mark { fill: var(--fluid); stroke: var(--edge-strong); stroke-width: .4; }
  @keyframes stage-land { from { opacity: 0; transform: translateY(-3px); } to { opacity: .9; transform: none; } }
  .magnet-body { fill: color-mix(in srgb, var(--surface) 82%, var(--edge)); stroke: var(--edge-strong); stroke-width: 1.6; }
  .magnet-pole { stroke: var(--edge-strong); stroke-width: .6; }
  .magnet-pole.north { fill: var(--danger); }
  .magnet-pole.south { fill: var(--primary); }
  .magnet-tool text { fill: white; font: 800 4px system-ui, sans-serif; }
  .magnet-tool .magnetic-reading { fill: var(--ink); font-size: 5px; paint-order: stroke; stroke: var(--surface); stroke-width: 2px; }
  .magnet-tool .magnetic-reading.empty { fill: var(--muted); }
  .magnetic-grain { stroke: color-mix(in srgb, currentColor 70%, black); stroke-width: .5; opacity: 0; animation: magnetic-arrive .7s ease-out forwards; animation-delay: var(--magnet-delay); }
  .condenser path { fill: none; stroke-linecap: round; stroke-linejoin: round; }
  .condenser .jacket { stroke: var(--edge-strong); stroke-width: 18; }
  .condenser .jacket-water { stroke: color-mix(in srgb, var(--cool) 22%, var(--surface)); stroke-width: 15; }
  .condenser .glass-tube { stroke: var(--edge-strong); stroke-width: 5; }
  .condenser .vapour-route { stroke: var(--surface); stroke-width: 3; }
  .condenser .condensate-route { stroke: color-mix(in srgb, var(--cool) 42%, var(--surface)); stroke-width: 3; }
  .condenser .column { stroke: var(--edge-strong); stroke-width: 1.6; }
  .condenser .stage { stroke: color-mix(in srgb, var(--instrument) 75%, var(--edge-strong)); stroke-width: .8; }
  .condenser .thermometer-bulb { fill: var(--hot); stroke: var(--edge-strong); stroke-width: .5; }
  .condenser text { fill: var(--ink); font: 700 10px system-ui, sans-serif; paint-order: stroke; stroke: var(--surface); stroke-width: 3px; }
  .condenser .azeotrope { fill: var(--hot); }
  .still-vapour { fill: var(--surface); stroke: var(--cool); stroke-width: .7; }
  .still-condensate, .still-drop { fill: color-mix(in srgb, var(--cool) 58%, var(--surface)); stroke: var(--edge-strong); stroke-width: .6; }
  .separator-stand, .separator-glass, .separator .stopcock { fill: none; stroke: var(--edge-strong); stroke-linecap: round; stroke-linejoin: round; }
  .separator-stand { stroke-width: 1.8; }
  .separator-glass { stroke-width: 1.5; }
  .separator .stopcock { stroke-width: 1.7; transform-origin: 13px 32px; animation: stopcock-open .55s ease-out both; }
  .separator .upper-layer { fill: var(--upper); fill-opacity: .72; stroke: none; }
  .separator .lower-layer { fill: var(--lower); fill-opacity: .85; stroke: none; }
  .drain-glass { fill: color-mix(in srgb, var(--cool) 13%, var(--surface)); stroke: var(--edge-strong); stroke-width: 1.5; }
  .drain-interface { fill: var(--edge-strong); opacity: .7; }
  .drain-outline, .drain-valve { fill: none; stroke: var(--edge-strong); stroke-width: 1.5; stroke-linejoin: round; stroke-linecap: round; }
  .drain-valve { animation: drain-valve var(--drain-duration) ease-in-out both; }
  .drain-flow { fill: none; stroke: color-mix(in srgb, var(--fluid) 74%, var(--cool)); stroke-width: var(--drain-width); stroke-linecap: round; stroke-dasharray: 5 2; animation: drain-jet .27s linear infinite; }
  .drain-final { display: none; }
  .separator text { fill: var(--ink); font: 700 5px system-ui, sans-serif; paint-order: stroke; stroke: var(--surface); stroke-width: 2px; }
  .drain-funnel .drain-caption { font-size: 9px; stroke-width: 3px; }
  .cable { fill: none; stroke-width: 4; stroke-linecap: round; stroke-dasharray: 10 5; animation: current 1s linear infinite; }
  .cable.positive { stroke: var(--danger); } .cable.negative { stroke: var(--primary); animation-direction: reverse; }
  .meter rect { fill: var(--surface); stroke: var(--instrument); stroke-width: 2; }
  .meter path { fill: none; stroke: var(--instrument); stroke-width: 1.5; }
  .meter circle { fill: var(--hot); }
  @keyframes pour { 0% { stroke-dashoffset: 1; opacity: 0; } 12% { opacity: 0.85; } 58% { stroke-dashoffset: 0; } 82% { opacity: 0.75; } 100% { stroke-dashoffset: -1; opacity: 0; } }
  @keyframes land { 0%, 58% { opacity: 0; } 72% { opacity: 0.7; } 100% { opacity: 0; } }
  @keyframes current { to { stroke-dashoffset: -30; } }
  @keyframes stopcock-open { from { transform: rotate(90deg); } }
  @keyframes drain-valve { 0%, 100% { transform: rotate(0); } 9%, 91% { transform: rotate(90deg); } }
  @keyframes drain-jet { to { stroke-dashoffset: -7; } }
  @keyframes settle-grain { from { opacity: 0; transform: translateY(-6px); } }
  @keyframes magnetic-arrive { 0% { opacity: 0; } 20%, 85% { opacity: 1; } 100% { opacity: .25; } }
  @media (prefers-reduced-motion: reduce) {
    .pour-glow,
    .pour-stream,
    .filter.loaded .residue-grain,
    .filter.loaded .residue,
    .separator .stopcock,
    .drain-valve,
    .separator .stage-tick,
    .cable { animation: none; }
    .pour-glow, .pour-stream { stroke-dashoffset: 0; }
    .pour-glow { opacity: .18; }
    .pour-stream { opacity: .62; }
    .still-vapour, .still-condensate, .still-drop, .still-ripple, .filtrate-drop, .filter-ripple { display: none; }
    .drain-motion, .drain-flow, .drain-ripple { display: none; }
    .drain-final { display: inline; }
    .landing, .liquid-transfer, .magnetic-grain, .extracted-mark { display: none; }
    .separator .stage-tick { opacity: .9; }
  }
</style>
