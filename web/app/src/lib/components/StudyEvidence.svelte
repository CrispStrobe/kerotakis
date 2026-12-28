<script lang="ts">
  import Chart from "./Chart.svelte";
  import { t } from "../i18n.svelte";
  import { endpointText, studyAxis, studyChart, type TitrationStudy } from "../labWork";

  let { study }: { study: TitrationStudy } = $props();
  const axis = $derived(studyAxis(study.variable));
  const chart = $derived(studyChart(study));
</script>

<p>{t("Computed from the sample at timeline step {step}.", { step: study.position })}</p>
{#if chart}<Chart spec={chart} />{/if}
<table>
  <thead><tr><th scope="col">{axis.label} ({axis.unit})</th><th scope="col">{t("Endpoint volume")} (mL)</th></tr></thead>
  <tbody>
    {#each study.rows as row (row.value)}
      <tr><td>{row.value.toPrecision(5)}</td><td>{endpointText(row, study.setup.maxSteps)}</td></tr>
    {/each}
  </tbody>
</table>

<style>
  table { width: 100%; border-collapse: collapse; font-variant-numeric: tabular-nums; }
  th, td { padding: .3rem .5rem; text-align: start; overflow-wrap: anywhere; border-bottom: 1px solid var(--edge); }
  tr { break-inside: avoid; }
</style>
