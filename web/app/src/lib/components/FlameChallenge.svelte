<script lang="ts">
  import { ELEMENTS } from "../elements";
  import emission from "../generated/flame-emission-v1.json";
  import { i18n, t } from "../i18n.svelte";

  let { onlesson, runAvailable, seriesAvailable }: {
    onlesson?: (file: string) => void;
    runAvailable: boolean;
    seriesAvailable: boolean;
  } = $props();

  const samples = ["Na", "K", "Li"].map((symbol) => ({
    element: ELEMENTS.find((entry) => entry.symbol === symbol)!,
    emission: emission.find((entry) => entry.element === symbol)!,
  }));
  const choices = ["crimson red", "bright yellow", "lilac"];
  const storageKey = "kerotakis.flame-predictions.v1";
  let predictions = $state<Record<string, string>>(loadPredictions());
  let checked = $state(false);
  const complete = $derived(samples.every(({ element }) => choices.includes(predictions[element.symbol] ?? "")));

  function loadPredictions(): Record<string, string> {
    try {
      const saved = JSON.parse(sessionStorage.getItem(storageKey) ?? "{}") as Record<string, unknown> | null;
      return Object.fromEntries(samples.flatMap(({ element }) => {
        const value = saved?.[element.symbol];
        return typeof value === "string" && choices.includes(value) ? [[element.symbol, value]] : [];
      }));
    } catch {
      return {};
    }
  }

  function storePrediction(symbol: string, value: string) {
    predictions[symbol] = value;
    checked = false;
    try {
      sessionStorage.setItem(storageKey, JSON.stringify(predictions));
    } catch {
      // The exercise also works with storage disabled.
    }
  }

  function lineColour(wavelength: number) {
    if (wavelength < 450) return "var(--spectrum-violet)";
    if (wavelength < 600) return "var(--spectrum-yellow)";
    if (wavelength < 630) return "var(--spectrum-orange)";
    return "var(--spectrum-red)";
  }

  function formatWavelengths(wavelengths: number[]) {
    const numbers = new Intl.NumberFormat(i18n.locale, { maximumFractionDigits: 6 });
    return new Intl.ListFormat(i18n.locale, { type: "unit" }).format(wavelengths.map((value) => numbers.format(value)));
  }
</script>

<p>{t("Predict a flame colour for each sample, then try the virtual flame tests.")}</p>
<div class="samples">
  {#each samples as { element, emission: reference } (element.symbol)}
    <div class="sample">
      <label for={`flame-prediction-${element.symbol}`}>{t(element.name)} ({element.symbol})</label>
      <select id={`flame-prediction-${element.symbol}`} value={predictions[element.symbol] ?? ""}
        onchange={(event) => storePrediction(element.symbol, event.currentTarget.value)}>
        <option value="">{t("Choose a colour")}</option>
        {#each choices as colour (colour)}
          <option value={colour}>{t(colour)}</option>
        {/each}
      </select>
      {#if checked}
        <p class="result" aria-live="polite">
          {t(predictions[element.symbol] === reference.colour ? "Matched: {colour}" : "Reference colour: {colour}", {
            colour: t(reference.colour),
          })}
        </p>
        <div class="spectrum" aria-hidden="true">
          {#each reference.lines as wavelength (wavelength)}
            <i style:left={`${(wavelength - 380) / 4}%`} style:background={lineColour(wavelength)}></i>
          {/each}
        </div>
        <div class="scale" aria-hidden="true"><span>380 nm</span><span>780 nm</span></div>
        <p class="lines">{t("Selected emission lines: {lines} nm", { lines: formatWavelengths(reference.lines) })}</p>
      {/if}
    </div>
  {/each}
</div>
{#if checked}
  <p>{t("Excited atoms emit at characteristic wavelengths. The markers show line positions only.")}</p>
{/if}
<div class="actions">
  {#if runAvailable && onlesson}
    <button type="button" disabled={!complete} onclick={() => onlesson?.("alkali-flame-predictions.lab")}>
      {t("Run the three-salt lesson")}
    </button>
  {/if}
  <button type="button" disabled={!complete} onclick={() => (checked = true)}>{t("Check predictions")}</button>
  {#if seriesAvailable && onlesson}
    <button type="button" onclick={() => onlesson?.("flame-colour-series.lab")}>{t("Open the full flame colour series")}</button>
  {/if}
</div>

<style>
  p { margin: 0.4rem 0; color: var(--dim); font-size: 0.8rem; }
  .samples { display: grid; grid-template-columns: repeat(auto-fit, minmax(9rem, 1fr)); gap: 0.5rem; }
  .sample { padding: 0.45rem; border: 1px solid var(--edge); border-radius: 0.4rem; min-width: 0; }
  label { display: block; margin-bottom: 0.25rem; font-weight: 700; font-size: 0.8rem; }
  select { width: 100%; }
  select, button {
    min-height: 36px;
    color: var(--ink);
    background: var(--panel-raised);
    border: 1px solid var(--edge);
    border-radius: 0.4rem;
    font: inherit;
    font-size: 0.8rem;
    padding: 0.2rem 0.45rem;
  }
  button:not(:disabled) { cursor: pointer; }
  button:disabled { opacity: 0.55; }
  .actions { display: flex; flex-wrap: wrap; gap: 0.35rem; margin-top: 0.6rem; }
  .result { color: var(--ink); }
  .spectrum { position: relative; background: var(--spectrum-field); height: 1rem; border-radius: 0.2rem; }
  .spectrum i { position: absolute; width: 2px; height: 100%; }
  .scale { display: flex; justify-content: space-between; color: var(--dim); font-size: 0.65rem; }
  .lines { font-size: 0.74rem; }
</style>
