<script lang="ts">
  import Chart from "./Chart.svelte";
  import type { ChartSpec } from "../chart";
  import { t, formatLocale } from "../i18n.svelte";
  import { thermalSummary, thermalTrace, type Frame } from "../thermalHistory";

  let { history, vessel, position, onjump, busy }: {
    history: Frame[];
    vessel: number;
    position: number;
    onjump?: (step: number) => void;
    busy: boolean;
  } = $props();

  let expanded = $state(false);
  let byStep = $state(false);
  const samples = $derived(thermalTrace(history, vessel, position));
  const summary = $derived(thermalSummary(samples));
  const fmt = $derived(new Intl.NumberFormat(formatLocale(), { maximumFractionDigits: 2 }));
  const precise = $derived(new Intl.NumberFormat(formatLocale(), { maximumSignificantDigits: 4 }));
  const useStep = $derived(byStep || samples[0]?.seconds === samples.at(-1)?.seconds);
  const title = $derived(t("Temperature history") + " · v" + (vessel + 1));
  const chart = $derived<ChartSpec>({
    title, x: useStep ? { label: t("Timeline step") } : { label: t("Vessel time"), unit: "s" },
    y: { label: t("temperature"), unit: "°C" },
    series: [{ name: title, kind: "scatter", points: samples.map(s => [useStep ? s.step : s.seconds, Number(s.celsius.toFixed(2))]) }],
    provenance: t("Samples at command boundaries. Changes between samples may be missed."),
  });

  function save() {
    const data = { format: "kerotakis-thermal-1", vesselId: vessel, simulated: true, samples };
    const blob = new Blob([JSON.stringify(data, null, 2) + "\n"], { type: "application/json" });
    const url = URL.createObjectURL(blob);
    const a = document.createElement("a");
    a.href = url;
    a.download = "thermal-v" + (vessel + 1) + ".json";
    a.click();
    setTimeout(() => URL.revokeObjectURL(url), 30000);
  }
</script>

{#if summary && samples.length > 1}
  <details class="thermal-history" bind:open={expanded}>
    <summary>{t("Temperature and reaction rates")}</summary>
    {#if expanded}
      <div class="readings">
        <div class="range">
          {#each [{label:t("Lowest sample"), point: summary.low}, {label:t("Highest sample"), point: summary.high}, {label:t("Latest sample"), point: summary.last}] as {label, point}}
            <button type="button" disabled={busy || !onjump || point.step === position}
              title={t("Timeline step {step}", { step: point.step })} onclick={() => onjump?.(point.step)}>
              <span>{label}</span><strong>{fmt.format(point.celsius)} °C</strong>
              <span>#{point.step} · {precise.format(point.seconds)} s</span>
            </button>
          {/each}
        </div>
        {#if samples[0]!.seconds !== summary.last.seconds}
          <label><input type="checkbox" bind:checked={byStep} /> {t("Plot by command number")}</label>
        {/if}
        {#if samples[0]!.step > 0}<p>{t("Only recent samples are shown.")}</p>{/if}
        <Chart spec={chart} />
        {#if samples.some(s => s.rates.length)}
          <p>{t("Rates show the reaction extent divided by the entire wait. A blank means no timed extent was reported.")}</p>
        {/if}
        <div class="scroll">
          <table>
            <thead><tr><th>#</th><th>s</th><th>°C</th><th>Δ °C</th></tr></thead>
            <tbody>
              {#each samples.slice().reverse() as s, i (s.step)}
                {@const previous = samples[samples.length - 2 - i]}
                <tr>
                  <td><button type="button" disabled={busy || !onjump || s.step === position}
                    aria-label={t("Timeline step {step}", { step: s.step })}
                    onclick={() => onjump?.(s.step)}>{s.step}</button></td>
                  <td>{precise.format(s.seconds)}</td>
                  <td>{fmt.format(s.celsius)}</td>
                  <td>{previous ? fmt.format(s.celsius - previous.celsius) : "—"}</td>
                </tr>
                {#if s.excursionsC.length}
                  <tr><td colspan="4" class="reaction">
                    {t("Within this step, time unknown")} · {s.excursionsC.map(x => fmt.format(x)).join(" → ")} °C
                  </td></tr>
                {/if}
                {#each s.rates as rate}
                  <tr><td colspan="4" class="reaction">
                    {rate.equation}<br />
                    {precise.format(rate.mol * 1000)} mmol / {precise.format(s.intervalSeconds!)} s
                    ≈ <strong>{precise.format(rate.molPerSecond * 1e6)} µmol/s</strong>
                  </td></tr>
                {/each}
              {/each}
            </tbody>
          </table>
        </div>
        <button type="button" onclick={save}>{t("Export readings")} · JSON</button>
      </div>
    {/if}
  </details>
{/if}

<style>
  details { border-bottom: 1px solid var(--edge); font-size: .76rem; min-width: 0; }
  summary { padding: .55rem; font-weight: 700; cursor: pointer; }
  .readings { display: grid; grid-template-columns: minmax(0, 1fr); gap: .55rem; padding: 0 .55rem .65rem; }
  .range { display: grid; grid-template-columns: repeat(auto-fit, minmax(min(6rem, 100%), 1fr)); gap: .3rem; }
  button { font: inherit; color: var(--ink); background: var(--panel-raised); border: 1px solid var(--edge);
    border-radius: .45rem; min-height: 36px; min-width: 36px; padding: .3rem; cursor: pointer; overflow-wrap: anywhere; }
  button:disabled { cursor: default; background: transparent; }
  .range strong { display: block; font-size: .92rem; margin: .2rem 0; }
  p, .range span { color: var(--dim); margin: 0; }
  .scroll { overflow: auto; max-height: 18rem; }
  table { width: 100%; border-collapse: collapse; font-variant-numeric: tabular-nums; }
  th, td { padding: .25rem; text-align: right; border-bottom: 1px solid var(--edge); }
  th { position: sticky; top: 0; background: var(--panel-raised); }
  .reaction { text-align: left; overflow-wrap: anywhere; padding-bottom: .55rem; }
</style>
