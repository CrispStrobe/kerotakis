<script lang="ts">
  import StudyEvidence from "./StudyEvidence.svelte";
  import { studyTitle, type LabWork } from "../labWork";
  import { t } from "../i18n.svelte";
  let { work }: { work: LabWork } = $props();
  const report = $derived(work.report);
  const study = $derived(work.studies.find(({ id }) => id === report.studyId));
</script>

{#if report.prediction || report.comparison || report.explanation || report.observations.length || study}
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
      <h4>{studyTitle(study.variable)}</h4>
      <StudyEvidence {study} />
    {/if}
    {#if report.comparison}<h3>{t("Prediction and result")}</h3><p>{report.comparison}</p>{/if}
    {#if report.explanation}<h3>{t("Explanation")}</h3><p>{report.explanation}</p>{/if}
  </section>
{/if}

<style>
  .printed-report { display: none; }
  @media print {
    .printed-report { display: block; color: black; }
    .printed-report p { white-space: pre-wrap; overflow-wrap: anywhere; }
    h2, h3, h4 { break-after: avoid; }
  }
</style>
