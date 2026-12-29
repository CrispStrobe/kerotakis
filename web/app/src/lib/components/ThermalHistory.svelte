<script lang="ts">
  import { onDestroy } from "svelte";
  import Chart from "./Chart.svelte";
  import type { ChartSpec } from "../chart";
  import { t, formatLocale } from "../i18n.svelte";
  import { thermalSummary, thermalTrace, plotOptions, validSampling, type SamplingRun, type Frame } from "../thermalHistory";

  let { history, vessel, position, onjump, busy, onsample, atEnd = true }: {
    history: Frame[];
    vessel: number;
    position: number;
    onjump?: (step: number) => void;
    busy: boolean;
    onsample?: SamplingRun;
    atEnd?: boolean;
  } = $props();

  let expanded = $state(false);
  let byStep = $state(false);
  const samples = $derived(thermalTrace(history, vessel, position));
  const summary = $derived(thermalSummary(samples));
  const fmt = $derived(new Intl.NumberFormat(formatLocale(), { maximumFractionDigits: 2 }));
  const precise = $derived(new Intl.NumberFormat(formatLocale(), { maximumSignificantDigits: 4 }));
  const useStep = $derived(byStep || samples[0]?.seconds === samples.at(-1)?.seconds);
  let seconds = $state(60);
  let count = $state(10);
  let done = $state(0);
  let target = $state(0);
  let controller = $state<AbortController | null>(null);
  const valid = $derived(validSampling(seconds, count));
  onDestroy(() => controller?.abort());
  async function start() {
    if (!onsample || !valid || controller || busy || !atEnd) return;
    controller = new AbortController();
    done = 0;
    target = count;
    try {
      await onsample(seconds, count, controller.signal, n => done = n);
    } finally {
      controller = null;
    }
  }

  let selected = $state("temperature");
  const options = $derived.by(() => {
    const choices = new Map<string, { name: string; unit?: string; points: [number, number][] }>();
    const add = (key: string, name: string, field: "celsius" | "ph" | "liquidMl", unit?: string) => {
      const points: [number, number][] = [];
      for (const sample of samples) {
        const value = sample[field];
        if (value != null) points.push([sample.step, value]);
      }
      if (points.length) choices.set(key, { name, unit, points });
    };
    add("temperature", t("temperature"), "celsius", "°C");
    add("ph", "pH", "ph");
    add("volume", t("Liquid volume"), "liquidMl", "mL");
    for (const [key, curve] of plotOptions(samples, t("Evaporated"))) choices.set(key, curve);
    return choices;
  });
  const metric = $derived(options.get(selected) ?? options.get("temperature"));
  const chart = $derived.by((): ChartSpec | null => {
    if (!metric) return null;
    const time = new Map(samples.map(s => [s.step, s.seconds]));
    const title = (metric.name.length > 38 ? t("Mean rate") : metric.name) + " · v" + (vessel + 1);
    const rate = metric.unit === "µmol/s";
    return {
      title, x: useStep ? { label: t("Timeline step") } : { label: t("Vessel time"), unit: "s" },
      y: { label: rate ? t("Mean rate") : metric.name, unit: metric.unit },
      series: [{ name: metric.name, kind: "scatter", points: metric.points.map(([step, value]) =>
        [useStep ? step : time.get(step)!, value]) }],
      provenance: rate ? t("Each point shows the mean rate over the wait ending here.")
        : t("Samples at command boundaries. Changes between samples may be missed."),
    };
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

{#if onsample || (summary && samples.length > 1)}
  <details class="thermal-history" bind:open={expanded} ontoggle={e => { if (!e.currentTarget.open) controller?.abort(); }}>
    <summary>{t("Temperature and reaction rates")}</summary>
    {#if expanded}
      <div class="readings">
        {#if onsample}
          <div class="sampler">
            <label>{t("Interval (s)")}<input type="number" min="1" max="3600" step="1" bind:value={seconds} disabled={!!controller} /></label>
            <label>{t("Intervals")}<input type="number" min="2" max="60" step="1" bind:value={count} disabled={!!controller} /></label>
          </div>
          {#if controller}
            <button type="button" onclick={() => controller?.abort()}>{t("Stop after this interval")}</button>
          {:else}
            <button type="button" onclick={start} disabled={!valid || busy || !atEnd}>{t("Sample whole bench")}{valid ? " · " + fmt.format(seconds * count) + " s" : ""}</button>
          {/if}
          <p role="status">{#if target}{done} / {target}{" · "}{/if}{!atEnd ? t("Return to the latest step to sample.") : t("Each interval adds a wait. Results can differ from one long wait.")}</p>
        {/if}
        {#if summary && samples.length > 1 && chart}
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
        {#if options.size > 1}
          <label>{t("Plot reading")}
            <select value={options.has(selected) ? selected : "temperature"} onchange={e => selected = e.currentTarget.value}>
              {#each options as [key, option]}<option value={key}>{option.name}</option>{/each}
            </select>
          </label>
        {/if}
        {#if metric && metric.name.length > 38}<p class="equation">{metric.name}</p>{/if}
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
                {#if s.ph != null || s.liquidMl != null}
                  <tr><td colspan="4" class="chem">{[s.ph != null ? "pH " + precise.format(s.ph) : "", s.liquidMl != null ? precise.format(s.liquidMl) + " mL" : ""].filter(Boolean).join(" · ")}</td></tr>
                {/if}
                {#if s.dose}
                  <tr><td colspan="4" class="reaction">
                    {s.dose.heating ? t("Heat supplied") : t("Heat removed")} · {precise.format(s.dose.delivered)} J<br />
                    {t("Temperature change")} · {precise.format(s.dose.sensible)} J
                    {#if s.dose.wall != null && s.dose.contents != null}
                      ({t("including wall")} · {precise.format(s.dose.wall)} J,
                      {t("contents")} · {precise.format(s.dose.contents)} J)
                    {/if}<br />
                    {t("Other changes")} · {precise.format(s.dose.other)} J
                  </td></tr>
                {/if}
                {#each s.surfaceLoss as loss}
                  <tr><td colspan="4" class="reaction">{t("Evaporated")} · {loss.species} · {precise.format(loss.mol * 1e6)} µmol</td></tr>
                {/each}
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
        {/if}
      </div>
    {/if}
  </details>
{/if}

<style>
  details { border-bottom: 1px solid var(--edge); font-size: .76rem; min-width: 0; }
  summary { padding: .55rem; font-weight: 700; cursor: pointer; }
  .readings { display: grid; grid-template-columns: minmax(0, 1fr); gap: .55rem; padding: 0 .55rem .65rem; }
  .sampler { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: .5rem; }
  .sampler input, select { display: block; width: 100%; box-sizing: border-box; padding: .4rem; margin-top: .2rem;
    color: var(--ink); background: var(--panel-raised); border: 1px solid var(--edge); border-radius: .4rem; min-height: 36px; }
  .equation { overflow-wrap: anywhere; }
  .chem { color: var(--dim); }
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
