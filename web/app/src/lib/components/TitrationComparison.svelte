<script lang="ts">
  import { onMount, untrack } from "svelte";
  import Chart from "./Chart.svelte";
  import { endpointText, studyOverlay, studyAxis, studyChart, studyCsv, studyRange, studyTitle, type StudyVariable, type TitrationStudy } from "../labWork";
  import { saveDocument } from "../documentExport";
  import { t } from "../i18n.svelte";
  import type { Session } from "../session.svelte";

  let { session, sweep = false, savedStudies = [], onSaveStudy, onclose }: {
    session: Session;
    sweep?: boolean;
    savedStudies?: TitrationStudy[];
    onSaveStudy?: (study: TitrationStudy) => void;
    onclose: () => void;
  } = $props();

  let dialog: HTMLDialogElement;
  let vessel = $state(untrack(() => session.selected));
  let titrant = $state("NaOH");
  let incrementMl = $state(1);
  let targetPh = $state(7);
  let first = $state(0.1);
  let second = $state(0.2);
  let samples = $state(7);
  let variable = $state<StudyVariable>("molarity");
  let fixedMolarity = $state(0.1);
  const bounds = $derived(studyRange(variable));
  let comparing = $state(false);
  let error = $state("");
  let result = $state<Awaited<ReturnType<Session["compareTitrations"]>> | null>(null);

  let study = $state<TitrationStudy | null>(null);
  let comparisonId = $state("");
  let thirdId = $state("");
  const primarySaved = $derived(savedStudies.some(({ id }) => id === study?.id));
  // i18n-ok: compare stored ids and sweep variables rather than display labels.
  const comparable = $derived(primarySaved ? savedStudies.filter(({ id, variable }) => id !== study?.id
    && variable === study?.variable) : []);
  const comparison = $derived(comparable.find(({ id }) => id === comparisonId) ?? null);
  const third = $derived(comparable.find(({ id }) => id === thirdId && id !== comparisonId));
  const selectedStudies = $derived(!study ? [] : !comparison ? [study]
    : third ? [study, comparison, third] : [study, comparison]);
  const chart = $derived(study ? comparison
    ? studyOverlay(selectedStudies, selectedStudies.map(savedName))
    : studyChart(study) : null);
  const hasSavedSample = $derived(study !== null && study.position <= session.commandLog.length
    && study.source.every((line, index) => line === session.commandLog[index]));
  const canRepeat = $derived(hasSavedSample && study?.position === session.position);

  function selectVariable(next: StudyVariable) {
    variable = next;
    [first, second] = next === "molarity" ? [0.1, 0.2] : [0.5, 2];
  }

  function loadStudy(stored: TitrationStudy) {
    study = stored;
    comparisonId = ""; thirdId = "";
    variable = stored.variable;
    ({ vessel, titrant, incrementMl, targetPh, molarity: fixedMolarity } = stored.setup);
    first = stored.rows[0]!.value;
    second = stored.rows.at(-1)!.value;
    samples = stored.rows.length;
    error = "";
  }

  function savedName(stored: TitrationStudy): string {
    const number = savedStudies.findIndex(({ id }) => id === stored.id) + 1;
    return t("Study {number}", { number });
  }

  function savedLabel(stored: TitrationStudy): string {
    return `${savedName(stored)} · ${studyTitle(stored.variable)} · v${stored.setup.vessel + 1} · ${t("Step {step}", { step: stored.position })}`;
  }

  async function exportStudy() {
    if (!study) return;
    try {
      await saveDocument(new File([studyCsv(study)], "titration-study.csv", { type: "text/csv" }));
    } catch (reason) {
      error = reason instanceof Error ? reason.message : String(reason);
    }
  }

  onMount(() => dialog.showModal());

  async function run(event: SubmitEvent) {
    event.preventDefault();
    if (comparing) return;
    comparing = true;
    result = null;
    study = null;
    comparisonId = ""; thirdId = "";
    error = "";
    try {
      const setup = { vessel, titrant, incrementMl, targetPh, maxSteps: 100 };
      if (sweep) {
        const settings = { ...setup, molarity: variable === "molarity" ? first : fixedMolarity,
          incrementMl: variable === "incrementMl" ? first : setup.incrementMl };
        const results = await session.studyTitration(settings, variable, first, second, samples);
        study = { ...results, id: crypto.getRandomValues(new Uint32Array(4)).join("-"), variable, setup: settings };
      }
      else result = await session.compareTitrations(setup, [first, second]);
    } catch (reason) {
      error = reason instanceof Error ? reason.message : String(reason);
    } finally {
      comparing = false;
    }
  }
</script>

<dialog bind:this={dialog} aria-labelledby="compare-titration" onclose={onclose} oncancel={(event) => {
  if (comparing) event.preventDefault();
}} onkeydown={(event) => event.stopPropagation()}>
  <header>
    <h2 id="compare-titration">{sweep ? t("Studies") : t("Titration comparison")}</h2>
    <button type="button" aria-label={t("close")} onclick={() => dialog.close()} disabled={comparing}>×</button>
  </header>
  <p>{sweep
    ? t("Vary one setting from timeline step {step}. Each run starts with the same sample.", { step: session.position })
    : t("Compare two titrant concentrations from timeline step {step}. Each run starts with the same sample.", { step: session.position })}</p>
  {#if sweep && savedStudies.length}
    <label>{t("Saved studies")}
      <select value={study?.id ?? ""} disabled={comparing} onchange={(event) => {
        const stored = savedStudies.find(({ id }) => id === event.currentTarget.value);
        if (stored) loadStudy(stored);
      }}>
        <option value="">{t("Choose a saved study")}</option>
        {#each savedStudies as stored (stored.id)}
          <option value={stored.id}>{savedLabel(stored)}</option>
        {/each}
      </select>
    </label>
  {/if}
  <form onsubmit={run} oninput={() => { result = null; study = null; comparisonId = ""; thirdId = ""; error = ""; }}>
    <fieldset disabled={comparing}>
      <label>{t("Sample vessel")}
        <select bind:value={vessel}>
          {#each session.scene?.vessels ?? [] as sample (sample.id)}
            <option value={sample.id}>v{sample.id + 1}</option>
          {/each}
        </select>
      </label>
      <label>{t("titrant")}
        <select bind:value={titrant}>
          <option value="NaOH">NaOH</option>
          <option value="HCl">HCl</option>
        </select>
      </label>
      {#if sweep}
        <label>{t("Sweep variable")}
          <select value={variable} onchange={(event) => selectVariable(event.currentTarget.value === "incrementMl" ? "incrementMl" : "molarity")}>
            <option value="molarity">{t("Titrant concentration")}</option>
            <option value="incrementMl">{t("Dose size")}</option>
          </select>
        </label>
        <label>{t("Minimum ({unit})", { unit: studyAxis(variable).unit })} <input type="number" bind:value={first} min={bounds[0]} max={bounds[1]} step="any" required /></label>
        <label>{t("Maximum ({unit})", { unit: studyAxis(variable).unit })} <input type="number" bind:value={second} min={bounds[0]} max={bounds[1]} step="any" required /></label>
        <label>{t("Number of trials")} <input type="number" bind:value={samples} min="2" max="20" required /></label>
      {:else}
        <label>{t("First concentration (M)")} <input type="number" bind:value={first} min="0.001" max="10" step="any" required /></label>
        <label>{t("Second concentration (M)")} <input type="number" bind:value={second} min="0.001" max="10" step="any" required /></label>
      {/if}
      {#if sweep && variable === "incrementMl"}
        <label>{t("Fixed titrant concentration (M)")} <input type="number" bind:value={fixedMolarity} min="0.001" max="10" step="any" required /></label>
      {:else}
        <label>{t("Dose size (mL)")} <input type="number" bind:value={incrementMl} min="0.01" max="100" step="any" required /></label>
      {/if}
      <label>{t("Target pH")} <input type="number" bind:value={targetPh} min="0" max="14" step="any" required /></label>
    </fieldset>
    <button type="submit" disabled={session.busy || (sweep ? !session.position || first >= second || (study !== null && !canRepeat) : first === second)}>{sweep ? t("Run study") : t("Compare pH curves")}</button>
  </form>
  {#if comparing}<p role="status">{sweep ? t("Computing the study…") : t("Computing both curves…")}</p>{/if}
  {#if error}<p role="alert">{error}</p>{/if}
  {#if result}
    <ul class="endpoints">
      {#each result.endpoints as reached, index (index)}
        <li>{result.chart.series[index]?.name} · {reached === null
          ? t("Endpoint status unavailable")
          : reached ? t("Target reached") : t("Target not reached within 100 doses")}</li>
      {/each}
    </ul>
    <Chart spec={result.chart} distinguishSeries />
  {/if}
  {#if study}
    {#if !canRepeat}
      <p>{t("The saved study belongs to a different bench step.")}</p>
      {#if hasSavedSample}
        <button type="button" disabled={session.busy} onclick={() => study && void session.jumpTo(study.position)}>{t("Go to study step")}</button>
      {/if}
    {/if}
    {#if comparable.length > 0}
      <label>{t("Compare with saved study")}
        <select bind:value={comparisonId} onchange={() => thirdId = ""}>
          <option value="">{t("Choose a saved study")}</option>
          {#each comparable as stored (stored.id)}
            <option value={stored.id}>{savedLabel(stored)}</option>
          {/each}
        </select>
      </label>
      {#if comparison && comparable.length > 1}
        <label>{t("Add a third study")}
          <select bind:value={thirdId}>
            <option value="">{t("Choose a saved study")}</option>
            {#each comparable.filter(({ id }) => id !== comparisonId) as stored (stored.id)}
              <option value={stored.id}>{savedLabel(stored)}</option>
            {/each}
          </select>
        </label>
      {/if}
    {:else if primarySaved && savedStudies.length > 1}
      <p>{t("Compare studies that sweep the same variable.")}</p>
    {/if}
    {#if chart}
      <Chart spec={chart} distinguishSeries={Boolean(comparison)} />
    {:else if third}
      <p>{t("No study recorded an endpoint volume.")}</p>
    {:else if comparison}
      <p>{t("Neither study recorded an endpoint volume.")}</p>
    {/if}
    <div class="study-results">
      {#each selectedStudies as item (item.id)}
        <table>
          <caption>
            <strong>{comparison ? savedName(item) : studyTitle(item.variable)}</strong>
            <span>{item.setup.titrant} · v{item.setup.vessel + 1} · {t("Step {step}", { step: item.position })}</span>
            <span>{t("Target pH")} {item.setup.targetPh} · {item.variable === "molarity"
              ? t("Dose size (mL)") + " " + item.setup.incrementMl
              : t("Fixed titrant concentration (M)") + " " + item.setup.molarity}</span>
          </caption>
          <thead><tr><th scope="col">{studyAxis(item.variable).label} ({studyAxis(item.variable).unit})</th><th scope="col">{t("Endpoint volume")} (mL)</th></tr></thead>
          <tbody>
            {#each item.rows as row (row.value)}
              <tr><td>{row.value.toPrecision(5)}</td><td>{endpointText(row, item.setup.maxSteps)}</td></tr>
            {/each}
          </tbody>
        </table>
      {/each}
    </div>
    {#if onSaveStudy && !primarySaved}
      <button type="button" onclick={() => study && onSaveStudy?.(study)}>{t("Keep study in session")}</button>
    {/if}
    <button type="button" onclick={() => void exportStudy()}>{t("Save study data (CSV)")}</button>
  {/if}
</dialog>

<style>
  dialog {
    width: min(94vw, 36rem);
    max-height: 90dvh;
    overflow: auto;
    border: 1px solid var(--edge);
    border-radius: 12px;
    background: var(--panel);
    color: var(--ink);
  }
  dialog::backdrop { background: var(--scrim); }
  header { display: flex; justify-content: space-between; align-items: center; gap: 1rem; }
  h2 { margin: 0; font-size: 1.15rem; }
  table { width: 100%; margin: 0.75rem 0; text-align: left; }
  .study-results { display: grid; grid-template-columns: repeat(auto-fit, minmax(min(100%, 14rem), 1fr)); gap: .75rem; align-items: start; }
  caption { text-align: start; padding: 0 .3rem .4rem; }
  caption span { display: block; font-size: .8rem; color: var(--dim); }
  th, td { padding: .3rem; }
  p, .endpoints { font-size: 0.88rem; }
  fieldset { display: grid; grid-template-columns: repeat(auto-fit, minmax(9rem, 1fr)); gap: 0.55rem; padding: 0; border: 0; margin: 0.8rem 0; }
  label { display: flex; flex-direction: column; font-size: 0.8rem; gap: 0.25rem; }
  input, select, button { min-height: 36px; border: 1px solid var(--edge); border-radius: 5px; background: var(--panel-raised); color: var(--ink); padding: 0.35rem 0.55rem; font: inherit; }
  button:not(:disabled) { cursor: pointer; }
</style>
