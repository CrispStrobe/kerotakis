<script lang="ts">
  import { onMount, untrack } from "svelte";
  import Chart from "./Chart.svelte";
  import type { ChartSpec } from "../chart";
  import { saveDocument } from "../documentExport";
  import { t } from "../i18n.svelte";
  import type { Session } from "../session.svelte";

  let { session, sweep = false, onclose }: { session: Session; sweep?: boolean; onclose: () => void } = $props();

  let dialog: HTMLDialogElement;
  let vessel = $state(untrack(() => session.selected));
  let titrant = $state("NaOH");
  let incrementMl = $state(1);
  let targetPh = $state(7);
  let first = $state(0.1);
  let second = $state(0.2);
  let samples = $state(7);
  let comparing = $state(false);
  let error = $state("");
  let result = $state<Awaited<ReturnType<Session["compareTitrations"]>> | null>(null);

  let study = $state<Awaited<ReturnType<Session["studyTitrantConcentration"]>> | null>(null);
  const studyChart = $derived.by((): ChartSpec | null => {
    if (!study) return null;
    const points: [number, number][] = [];
    for (const row of study.rows) {
      if (row.endpointMl !== null) points.push([row.molarity, row.endpointMl]);
    }
    return points.length ? {
      title: t("Titrant concentration study"),
      x: { label: t("Titrant concentration"), unit: "mol/L" },
      y: { label: t("Endpoint volume"), unit: "mL" },
      provenance: t("Computed from the sample at timeline step {step}.", { step: study.position }),
      series: [{ kind: "scatter", name: t("Endpoint volume"), points }],
    } : null;
  });

  async function exportStudy() {
    if (!study) return;
    const csv = ["titrant,concentration_mol_per_l,endpoint_volume_ml,endpoint_status,sample_vessel,target_ph,dose_ml,max_doses,timeline_step"];
    for (const row of study.rows) {
      const status = row.endpointMl !== null ? "reached" : row.reached === false ? "not_reached" : "unavailable";
      csv.push([titrant, row.molarity, row.endpointMl ?? "", status, `v${vessel + 1}`,
        targetPh, incrementMl, 100, study.position].join(","));
    }
    try {
      await saveDocument(new File([csv.join("\r\n") + "\r\n"], "titration-study.csv", { type: "text/csv" }));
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
    error = "";
    try {
      const setup = { vessel, titrant, incrementMl, targetPh, maxSteps: 100 };
      if (sweep) study = await session.studyTitrantConcentration(setup, first, second, samples);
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
    <h2 id="compare-titration">{sweep ? t("Titrant concentration study") : t("Titration comparison")}</h2>
    <button type="button" aria-label={t("close")} onclick={() => dialog.close()} disabled={comparing}>×</button>
  </header>
  <p>{sweep
    ? t("Vary titrant concentration from timeline step {step}. Each run starts with the same sample.", { step: session.position })
    : t("Compare two titrant concentrations from timeline step {step}. Each run starts with the same sample.", { step: session.position })}</p>
  <form onsubmit={run} oninput={() => { result = null; study = null; error = ""; }}>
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
      <label>{sweep ? t("Lowest concentration (M)") : t("First concentration (M)")} <input type="number" bind:value={first} min="0.001" max="10" step="any" required /></label>
      <label>{sweep ? t("Highest concentration (M)") : t("Second concentration (M)")} <input type="number" bind:value={second} min="0.001" max="10" step="any" required /></label>
      {#if sweep}
        <label>{t("Number of concentrations")} <input type="number" bind:value={samples} min="2" max="20" required /></label>
      {/if}
      <label>{t("Dose size (mL)")} <input type="number" bind:value={incrementMl} min="0.01" max="100" step="any" required /></label>
      <label>{t("Target pH")} <input type="number" bind:value={targetPh} min="0" max="14" step="any" required /></label>
    </fieldset>
    <button type="submit" disabled={session.busy || (sweep ? first >= second : first === second)}>{sweep ? t("Run study") : t("Compare pH curves")}</button>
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
    {#if studyChart}<Chart spec={studyChart} />{/if}
    <table>
      <thead><tr><th scope="col">{t("Titrant concentration")} (M)</th><th scope="col">{t("Endpoint volume")} (mL)</th></tr></thead>
      <tbody>
        {#each study.rows as row (row.molarity)}
          <tr><td>{row.molarity.toPrecision(5)}</td><td>{row.endpointMl !== null
            ? row.endpointMl.toPrecision(5)
            : row.reached === false ? t("Target not reached within 100 doses") : t("Endpoint status unavailable")}</td></tr>
        {/each}
      </tbody>
    </table>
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
  dialog::backdrop { background: rgb(10 18 26 / 60%); }
  header { display: flex; justify-content: space-between; align-items: center; gap: 1rem; }
  h2 { margin: 0; font-size: 1.15rem; }
  table { width: 100%; margin: 0.75rem 0; text-align: left; }
  th, td { padding: .3rem; }
  p, .endpoints { font-size: 0.88rem; }
  fieldset { display: grid; grid-template-columns: repeat(auto-fit, minmax(9rem, 1fr)); gap: 0.55rem; padding: 0; border: 0; margin: 0.8rem 0; }
  label { display: flex; flex-direction: column; font-size: 0.8rem; gap: 0.25rem; }
  input, select, button { min-height: 36px; border: 1px solid var(--edge); border-radius: 5px; background: var(--panel-raised); color: var(--ink); padding: 0.35rem 0.55rem; font: inherit; }
  button:not(:disabled) { cursor: pointer; }
</style>
