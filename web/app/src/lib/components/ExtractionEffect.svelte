<svelte:options namespace="svg" />

<script lang="ts">
  import type { ExtractionRun } from "../magnitudes";
  import { t } from "../i18n.svelte";
  import { typesetFormula } from "../formula";

  let { run, x, y, seconds }: { run: ExtractionRun; x: number; y: number; seconds: number } = $props();
  const barWidth = 160;
  const rows = $derived.by(() => {
    const split = run.solutes.map(({ species, extracted, remaining, singleStageEfficiency }) => ({
      species, extracted, remaining, singleStageEfficiency,
    }));
    const retained = run.retained.map(({ species, moles }) => ({
      species, extracted: 0, remaining: moles, singleStageEfficiency: undefined,
    }));
    const all = [...split, ...retained].filter((row) => row.extracted + row.remaining > 0)
      .sort((a, b) => b.extracted + b.remaining - (a.extracted + a.remaining));
    if (all.length <= 6) return all;
    const extra = all.slice(5);
    return [...all.slice(0, 5), {
      species: `+${extra.length}`,
      extracted: extra.reduce((sum, row) => sum + row.extracted, 0),
      remaining: extra.reduce((sum, row) => sum + row.remaining, 0),
      singleStageEfficiency: undefined,
    }];
  });
  const hasComparison = $derived(run.stages > 1 && rows.some((row) => row.singleStageEfficiency !== undefined));
  const height = $derived(32 + rows.length * 30 + (hasComparison ? 16 : 0));

  function displayShare(fraction: number) {
    const format = (percent: number) => percent.toLocaleString(undefined, { maximumFractionDigits: 2 });
    if (fraction > 0 && fraction < .0001) return `<${format(.01)}%`;
    if (fraction < 1 && fraction > .9999) return `>${format(99.99)}%`;
    return `${format(fraction * 100)}%`;
  }
</script>

<g class="extraction-cutaway" data-stages={run.stages} data-solvent-mol={run.totalSolventMoles}
  transform={`translate(${x - 99} ${Math.max(y - height, 0)})`}
  style:--split-time={`${Math.min(1.7, seconds * .52)}s`}>
  <rect class="panel" width="198" {height} rx="10" />
  <text class="phase" x="12" y="16">{t("water")}</text>
  <text class="phase solvent" x="186" y="16" text-anchor="end">{t(run.solvent)} · ×{run.stages}</text>
  {#each rows as row, i (i)}
    {@const taken = Math.max(0, Math.min(1, row.extracted / (row.extracted + row.remaining)))}
    {@const reference = row.singleStageEfficiency}
    <g class="extract-row" data-species={row.species} data-extracted={row.extracted} data-remaining={row.remaining}
      transform={`translate(12 ${24 + 30 * i})`}>
      <text class="solute" y="8">{typesetFormula(t(row.species))}</text>
      <text class="solute share" x="174" y="8" text-anchor="end">{displayShare(taken)}</text>
      <rect class="aqueous" y="13" width={barWidth} height="8" rx="4" />
      {#if taken > 0}
        <rect class="organic" x={barWidth * (1 - taken)} y="13" width={barWidth * taken} height="8" rx="4"
          style:--split-delay={`${i * .06}s`} />
      {/if}
      {#if run.stages > 1 && reference !== undefined}
        {@const boundary = barWidth * (1 - Math.max(0, Math.min(1, reference)))}
        <path class="baseline" d={`M${boundary} 11 V23`} data-single-stage={reference} />
      {/if}
    </g>
  {/each}
  {#if hasComparison}
    <path class="baseline" d={`M16 ${height - 13} v8`} />
    <text class="legend" x="22" y={height - 6}>×1</text>
  {/if}
</g>

<style>
  .panel { fill: var(--surface); stroke: var(--edge-strong); stroke-width: 1.25; }
  text { fill: var(--ink); font: 700 10px system-ui, sans-serif; }
  .phase { fill: var(--cool); }
  .solvent, .share { fill: var(--ink); }
  .aqueous { fill: color-mix(in srgb, var(--cool) 30%, var(--surface)); }
  .organic {
    fill: color-mix(in srgb, var(--primary) 75%, var(--surface));
    transform-box: fill-box;
    transform-origin: right center;
    animation: partition var(--split-time) ease-out var(--split-delay) both;
  }
  .baseline { fill: none; stroke: var(--ink); stroke-width: 1.2; stroke-dasharray: 2 1; }
  .legend { fill: var(--muted); font-size: 9px; }
  @keyframes partition { from { transform: scaleX(0); } }
  @media (prefers-reduced-motion: reduce) {
    .organic { animation: none; }
  }
</style>
