<svelte:options namespace="svg" />

<script lang="ts">
  import type { Glassware } from "../glassware";
  import { t } from "../i18n.svelte";
  import { scatter } from "./vesselHelpers";

  let { geom, liquidH, temperatureMotion, formatReading }: {
    geom: Glassware;
    liquidH: number;
    temperatureMotion: { at: number; from: number; to: number; delta: number; magnitude: number } | null;
    formatReading: (value: number, digits: number) => string;
  } = $props();
</script>

{#if temperatureMotion}
  {@const warming = temperatureMotion.delta > 0}
  {@const sign = warming ? -1 : 1}
  {@const arc = Math.min(4, liquidH * .15)}
  {@const origin = warming ? geom.by - arc : geom.by - liquidH + arc}
  {@const travel = sign * (liquidH - 2 * arc)}
  {@const count = Math.round(3 + 3 * temperatureMotion.magnitude)}
  {#key temperatureMotion.at}
    <g class="temperature-motion" class:warming
      data-from-k={temperatureMotion.from} data-to-k={temperatureMotion.to} data-delta-k={temperatureMotion.delta}
      style={`--thermal-travel:${travel}px;--thermal-strength:${.45 + .45 * temperatureMotion.magnitude}`}>
      <title>{t("temperature change")} · {formatReading(temperatureMotion.from - 273.15, 1)} °C → {formatReading(temperatureMotion.to - 273.15, 1)} °C</title>
      {#each Array.from({ length: count }, (_, i) => i) as i (i)}
        {@const halfWidth = geom.iw * (.23 + .20 * scatter(i, 2))}
        <path class="temperature-band"
          d={`M ${50 - halfWidth} ${origin} Q 50 ${origin + arc * sign} ${50 + halfWidth} ${origin}`}
          style={`--thermal-delay:${i * .17}s`} />
      {/each}
      <path class="temperature-direction"
        d={`M 50 ${geom.by - liquidH / 2 - arc * sign} v ${arc * sign * 2} m -3 ${-arc * sign} l 3 ${arc * sign} l 3 ${-arc * sign}`} />
    </g>
  {/key}
{/if}

<style>
  .temperature-motion { --thermal-ink: var(--cool); pointer-events: none; }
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
    .temperature-band { display: none; }
  }
</style>
