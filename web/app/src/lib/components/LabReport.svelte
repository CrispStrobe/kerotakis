<script lang="ts">
  import { onMount } from "svelte";
  import Chart from "./Chart.svelte";
  import { t } from "../i18n.svelte";
  import { studyChart, studyTitle, type LabWork, type LabReport, type PinnedObservation } from "../labWork";

  let { work, observation, onchange, onclose }: {
    work: LabWork;
    observation: PinnedObservation | null;
    onchange: (report: LabReport) => void;
    onclose: () => void;
  } = $props();
  let dialog: HTMLDialogElement;
  const report = $derived(work.report);
  const attachedStudy = $derived(work.studies.find(({ id }) => id === report.studyId));
  const chart = $derived(attachedStudy ? studyChart(attachedStudy) : null);
  onMount(() => dialog.showModal());

  function pin() {
    if (!observation) return;
    onchange({ ...report, observations: [...report.observations, observation] });
  }
</script>

<dialog bind:this={dialog} aria-labelledby="lab-report" onclose={onclose} onkeydown={(event) => event.stopPropagation()}>
  <h2 id="lab-report">{t("Lab report")}</h2>
  <label>{t("Prediction")}
    <textarea rows="3" placeholder={t("What do you expect at the titration endpoint?")} value={report.prediction}
      onchange={(event) => onchange({ ...report, prediction: event.currentTarget.value })}></textarea>
  </label>
  <h3>{t("Evidence")}</h3>
  <button type="button" onclick={pin} disabled={!observation || report.observations.some((item) => item.position === observation?.position && item.command === observation.command && item.observation === observation.observation)}>{t("Pin current timeline step")}</button>
  {#if report.observations.length}
    <ol>
      {#each report.observations as item, index (index)}
        <li>
          {t("Step {step}", { step: item.position })} · <code>{item.command}</code>
          {#if item.observation}<p>{item.observation}</p>{/if}
          <button type="button" onclick={() => onchange({ ...report, observations: report.observations.filter((_, offset) => offset !== index) })}>{t("Remove observation")}</button>
        </li>
      {/each}
    </ol>
  {/if}
  {#if work.studies.length}
    <label>{t("Study evidence")}
      <select value={report.studyId ?? ""} onchange={(event) => onchange({ ...report, studyId: event.currentTarget.value || null })}>
        <option value="">{t("No attached study")}</option>
        {#each work.studies as study (study.id)}
          <option value={study.id}>{studyTitle(study.variable)} · {t("Step {step}", { step: study.position })}</option>
        {/each}
      </select>
    </label>
  {/if}
  {#if chart}<Chart spec={chart} />{/if}
  <label>{t("Explanation")}
    <textarea rows="3" placeholder={t("How does the evidence support your explanation?")} value={report.explanation}
      onchange={(event) => onchange({ ...report, explanation: event.currentTarget.value })}></textarea>
  </label>
  <button type="button" onclick={() => dialog.close()}>{t("close")}</button>
</dialog>

<style>
  dialog { width: min(94vw, 36rem); max-height: 90dvh; overflow: auto; border: 1px solid var(--edge); border-radius: 12px; background: var(--panel); color: var(--ink); }
  dialog::backdrop { background: rgb(10 18 26 / 60%); }
  h2 { margin-top: 0; }
  label { display: grid; gap: .35rem; margin: .9rem 0; }
  textarea { width: 100%; resize: vertical; }
  textarea, select, button { min-height: 44px; border: 1px solid var(--edge); border-radius: 5px; background: var(--panel-raised); color: var(--ink); padding: .35rem .55rem; font: inherit; }
  li { margin: .6rem 0; }
</style>
