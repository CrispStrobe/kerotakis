<script lang="ts">
  import OxygenCurve from "./OxygenCurve.svelte";
  import FoamSeries from "./FoamSeries.svelte";
  import { untrack } from "svelte";
  import { t, formatLocale } from "../i18n.svelte";
  import { calibrate, studies, foamDoi, foams, foamModel } from "../referenceModels";

  let { temperatureK, label, liquidMl, initial = "zinc" }: {
    temperatureK?: number; label?: string; liquidMl?: number; initial?: keyof typeof studies | "foam";
  } = $props();
  let selected = $state<keyof typeof studies | "foam">(untrack(() => initial));
  let sample = $state(0);
  let position = $state(50);
  const number = $derived(new Intl.NumberFormat(formatLocale(), { maximumSignificantDigits: 4 }));
  const fmt = (n: number) => number.format(n);
  const study = $derived(selected === "foam" ? null : studies[selected]);
  const fit = $derived(study ? calibrate(study) : null);
  const foam = $derived(foamModel(sample));
  const unit = $derived(study ? study.unit : "cm");
  const xUnit = $derived(study ? study.law === "power" ? "M HCl" : "K" : "min");
  const min = $derived(fit?.min ?? 0);
  const max = $derived(fit?.max ?? foam.half);
  const x = $derived(min + (max - min) * position / 100);
  const predict = $derived(fit?.predict ?? foam.predict);
  const readings = $derived(study?.points ?? [[0, foam.height], [foam.half, foam.height / 2]] as const);
  const peak = $derived(Math.max(...readings.map(p => p[1]), predict(max)!, predict(min)!));
  const px = (value: number) => 8 + 284 * (value - min) / (max - min);
  const py = (value: number) => 102 - 94 * value / peak;
  const path = $derived(Array.from({ length: 61 }, (_, i) => {
    const value = min + (max - min) * (i / 60);
    return px(value) + "," + py(predict(value)!);
  }).join(" "));
</script>

<section>
  <label>{t("Published measurements")}
    <select bind:value={selected}>
      <option value="zinc">{t("Zinc mass loss")}</option>
      <option value="aluminium">{t("Aluminium · temperature")}</option>
      <option value="acid">{t("Aluminium · acid concentration")}</option>
      <option value="foam">{t("Air foam · height decay")}</option>
    </select>
  </label>
  {#if study && fit}
    <strong>{study.fixed}</strong>
    <div>{study.law === "power" ? t("Apparent order") : "Arrhenius · Eₐ"} ≈
      {study.law === "power" ? fmt(fit.slope) : fmt(fit.slope / 1000) + " kJ/mol"}</div>
    {#if study.law === "arrhenius" && temperatureK != null}
      <button disabled={fit.predict(temperatureK) == null}
        onclick={() => { if (temperatureK != null && fit?.predict(temperatureK) != null)
          position = 100 * (temperatureK - min) / (max - min); }}>
        {t("Use vessel temperature")} · {fmt(temperatureK)} K
      </button>
    {/if}
  {:else}
    <label>{t("Foam sample")} · 25 °C
      <select bind:value={sample}>
        {#each foams as row, i}
          <option value={i}>#{i + 1} · {row[0]} · {fmt(row[1])} × CMC · {row[5]} min</option>
        {/each}
      </select>
    </label>
    <div>{foam.salt} · pH {fmt(foam.ph)} · t½ = {foam.half} min</div>
    <div>h(t) = h₀ exp(−kt) · k ≈ {fmt(foam.decayPerMinute)} min⁻¹</div>
    {#if foam.halfTimes.length > 1}
      <strong>{t("Same listed conditions, different half-times")} · {foam.halfTimes.join(" / ")} min</strong>
    {/if}
  {/if}
  <svg viewBox="0 0 300 110" aria-hidden="true">
    <path d="M8 5 V102 H292" fill="none" stroke="currentColor" opacity=".35"/>
    <polyline points={path} fill="none" stroke="currentColor" stroke-width="2"/>
    {#each readings as [a, b]}
      <circle cx={px(a)} cy={py(b)} r="3" fill="currentColor"/>
    {/each}
    <line x1={px(x)} x2={px(x)} y1="4" y2="102" stroke="currentColor" stroke-dasharray="3 3"/>
    <circle cx={px(x)} cy={py(predict(x)!)} r="5" stroke="currentColor" stroke-width="2" fill="var(--panel-raised)"/>
  </svg>
  <div class="ends"><span>{fmt(min)} {xUnit}</span><span>{fmt(max)} {xUnit}</span></div>
  <label>{t("Model estimate")}
    <input type="range" min="0" max="100" step="any" bind:value={position}
      aria-valuetext={fmt(x) + " " + xUnit} />
  </label>
  <output>{fmt(x)} {xUnit} → {fmt(predict(x)!)} {unit}</output>
  <table>
    <caption>{unit}</caption>
    <thead><tr><th>{xUnit}</th><th>{t("Measured")}</th><th>{t("Fitted")}</th></tr></thead>
    <tbody>{#each readings as [a, b]}
      <tr><td>{fmt(a)}</td><td>{fmt(b)}</td><td>{fmt(predict(a)!)}</td></tr>
    {/each}</tbody>
  </table>
  {#if fit}
    <p>{t("Prediction error with each interior point left out")}</p>
    {#each fit.checks as check}
      <div>{fmt(check.x)} {xUnit} · {fmt(check.errorPct)}%</div>
    {/each}
    {#if selected === "zinc"}
      <p>{t("The implied area conflicts with the coupon dimensions. Absolute rates are uncertain.")}</p>
    {/if}
  {:else}
    <p>{t("The curve assumes exponential decay between the initial height and the measured half-time. These air foams differ from peroxide foam.")}</p>
  {/if}
  <p>{t("Reference only. The vessel and reaction settings stay unchanged.")}</p>
  <a href={"https://doi.org/" + (study?.doi ?? foamDoi)} rel="noopener noreferrer" target="_blank">
    {study?.source ?? "Emami et al. (2022) · 5"} ↗
  </a>
  <OxygenCurve {label} {liquidMl} />
  <FoamSeries />
</section>

<style>
  section { display: grid; gap: .4rem; padding: .6rem; font-size: .76rem; font-variant-numeric: tabular-nums; }
  section > *, label { min-width: 0; }
  label { display: grid; gap: .2rem; }
  input, select, svg { width: 100%; margin: 0; }
  button, select { font: inherit; color: var(--ink); background: var(--panel-raised); border: 1px solid var(--edge); border-radius: 6px; min-height: 34px; }
  button:disabled { opacity: .6; }
  output { font-weight: 700; }
  .ends { display: flex; justify-content: space-between; }
  p, .ends { margin: 0; color: var(--dim); }
  caption { text-align: right; color: var(--dim); }
  th, td { text-align: right; padding: .18rem; border-bottom: 1px solid var(--edge); }
  th:first-child, td:first-child { text-align: left; }
  a { color: inherit; }
</style>
