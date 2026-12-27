<svelte:options namespace="svg" />

<script lang="ts">
  import type { Glassware } from "../glassware";
  import { t } from "../i18n.svelte";
  import type { SceneVessel } from "../host/EngineHost";
  import { surfaceParticleX } from "./vesselHelpers";

  let { geom, liquidH, vessel, spreading }: {
    geom: Glassware;
    liquidH: number;
    vessel: SceneVessel;
    spreading: boolean;
  } = $props();
</script>

{#if vessel.surface_particles && vessel.liquid && liquidH > 0}
  {@const particleCount = Math.max(5, Math.round(5 + vessel.surface_particles.coverage_fraction * 20))}
  <g
    class="surface-particles"
    class:spreading
    style={`transform-origin:50px ${geom.by - liquidH}px`}
  >
    <title>{t("modeled floating {material}; central clearing {percent}%", {
      material: t(vessel.surface_particles.material),
      percent: Math.round(vessel.surface_particles.cleared_fraction * 100),
    })}</title>
    {#each Array.from({ length: particleCount }, (_, i) => i) as i (i)}
      <circle
        class="surface-particle"
        cx={surfaceParticleX(geom.ix, geom.iw, i, particleCount, vessel.surface_particles.cleared_fraction)}
        cy={geom.by - liquidH - 0.8 - (i % 3) * 0.55}
        r={0.65 + (i % 2) * 0.25}
      />
    {/each}
  </g>
{/if}

<style>
  .surface-particle {
    fill: var(--surface-grain);
    stroke: var(--surface-grain-edge);
    stroke-width: 0.25;
  }
  .surface-particles.spreading {
    animation: surface-spread 780ms cubic-bezier(.16, .82, .2, 1) both;
  }
  @keyframes surface-spread {
    from { transform: scaleX(0.16); opacity: 0.72; }
    to { transform: scaleX(1); opacity: 1; }
  }
  @media (prefers-reduced-motion: reduce) {
    .surface-particles.spreading { animation: none; }
  }
</style>
