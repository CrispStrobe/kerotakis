<script lang="ts">
  import StudyEvidence from "./StudyEvidence.svelte";
  import { t } from "../i18n.svelte";
  import { reflectionPrompt, studyTitle, type LabWork, type LabReport, type PinnedObservation } from "../labWork";

  let { work, observation, onchange, onclose }: {
    work: LabWork;
    observation: PinnedObservation | null;
    onchange: (report: LabReport) => void;
    onclose: () => void;
  } = $props();
  const report = $derived(work.report);
  const attachedStudy = $derived(work.studies.find(({ id }) => id === report.studyId));

  function pin() {
    if (!observation) return;
    onchange({ ...report, observations: [...report.observations, observation] });
  }
</script>

<section class="lab-report-editor" aria-labelledby="lab-report">
  <h2 id="lab-report">{t("Lab report")}</h2>
  <label>{t("Prediction")}
    <textarea rows="3" placeholder={attachedStudy ? t("What do you expect at the titration endpoint?") : t("Write what you expect to observe and why.")} value={report.prediction}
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
  {#if attachedStudy}<StudyEvidence study={attachedStudy} />{/if}
  <p class="prompt" role="status">{reflectionPrompt(work)}</p>
  <label>{t("Prediction and result")}
    <textarea rows="3" placeholder={t("Which observation supports or challenges your prediction?")} value={report.comparison ?? ""}
      onchange={(event) => onchange({ ...report, comparison: event.currentTarget.value })}></textarea>
  </label>
  <label>{t("Explanation")}
    <textarea rows="3" placeholder={t("How does the evidence support your explanation?")} value={report.explanation}
      onchange={(event) => onchange({ ...report, explanation: event.currentTarget.value })}></textarea>
  </label>
  <button type="button" onclick={onclose}>{t("close")}</button>
</section>

<style>
  .lab-report-editor { padding: .8rem; border-bottom: 1px solid var(--edge); background: var(--panel); color: var(--ink); }
  @media print { .lab-report-editor { display: none; } }
  h2 { margin-top: 0; }
  label { display: grid; gap: .35rem; margin: .9rem 0; }
  textarea { width: 100%; resize: vertical; }
  textarea, select, button { min-height: 44px; border: 1px solid var(--edge); border-radius: 5px; background: var(--panel-raised); color: var(--ink); padding: .35rem .55rem; font: inherit; }
  .prompt { padding: .6rem .8rem; border-inline-start: 3px solid var(--ink); background: var(--panel-raised); }
  li { margin: .6rem 0; }
</style>
