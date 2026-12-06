<script lang="ts">
  import Chart from "./Chart.svelte";
  import { endpointText, studyAxis, studyChart, studyTitle, type LabWork } from "../labWork";
  import { t } from "../i18n.svelte";
  let { work }: { work: LabWork } = $props();
  const report = $derived(work.report);
  const study = $derived(work.studies.find(({ id }) => id === report.studyId));
  const chart = $derived(study ? studyChart(study) : null);
</script>

{#if report.prediction || report.explanation || report.observations.length || study}
  <section class="printed-report" aria-label={t("Lab report")}>
    <h2>{t("Lab report")}</h2>
    {#if report.prediction}<h3>{t("Prediction")}</h3><p>{report.prediction}</p>{/if}
    {#if report.observations.length || study}<h3>{t("Evidence")}</h3>{/if}
    {#if report.observations.length}
      <ul>
        {#each report.observations as item, index (index)}
          <li>{t("Step {step}", { step: item.position })} · <code>{item.command}</code>{#if item.observation} · {item.observation}{/if}</li>
        {/each}
      </ul>
    {/if}
    {#if study}
      {@const axis = studyAxis(study.variable)}
      <h4>{studyTitle(study.variable)}</h4>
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
    {/if}
    {#if report.explanation}<h3>{t("Explanation")}</h3><p>{report.explanation}</p>{/if}
  </section>
{/if}

<style>
  .printed-report { display: none; }
  @media print {
    .printed-report { display: block; color: black; }
    .printed-report p { white-space: pre-wrap; overflow-wrap: anywhere; }
    h2, h3, h4 { break-after: avoid; }
    th, td { padding: .2rem .55rem; text-align: left; }
    tr { break-inside: avoid; }
  }
</style>
