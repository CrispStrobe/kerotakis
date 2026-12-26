<script lang="ts">
  import type { SceneVessel } from "../host/EngineHost";
  import { KINDS } from "../glassware";
  import { i18n, t } from "../i18n.svelte";

  let { vessel, onclose }: { vessel: SceneVessel; onclose: () => void } = $props();

  const units: Record<string, string> = { temperature: "°C", ionic_strength: "mol/kgw", foam_height_cm: "cm" };
  const READING_LABELS: Record<string, string> = {
    temperature: "temperature", ph: "pH", ionic_strength: "ionic strength", pe: "pe", foam_height_cm: "foam height",
  };
  const BOUNDARY_LABELS: Record<string, string> = {
    sealed: "sealed", pressure_controlled: "pressure-controlled", swept: "swept with carrier gas",
  };
  const boundaryLabel = $derived(BOUNDARY_LABELS[vessel.boundary]);
  const readings = $derived([
    { key: "temperature", value: vessel.temperature_k - 273.15, confidence: "computed" },
    ...vessel.badges,
  ]);
  const number = $derived(new Intl.NumberFormat(i18n.locale, { maximumSignificantDigits: 4 }));
</script>

<section class="readings" aria-label={t("Measurements for v{vessel}", { vessel: vessel.id + 1 })}>
  <header>
    <strong>{t("Measurements for v{vessel}", { vessel: vessel.id + 1 })}</strong>
    <button type="button" aria-label={t("close")} onclick={onclose}>×</button>
  </header>
  <dl>
    {#each readings as reading (reading.key)}
      <dt>{t(READING_LABELS[reading.key] ?? reading.key.replaceAll("_", " "))}</dt>
      <dd title={t(reading.confidence)}>{number.format(reading.value)} {units[reading.key] ?? ""}</dd>
    {/each}
    {#if KINDS[vessel.label]}
      <dt>{t("Mouth diameter (model)")}</dt><dd>Ø {Math.round(KINDS[vessel.label]!.mouthMm)} mm</dd>
    {/if}
    {#if vessel.foam}
      <dt>{t("foam volume")}</dt><dd>{number.format(vessel.foam.volume_liters * 1000)} mL</dd>
      {#if vessel.boundary === "open" && vessel.foam.overflow_liters > 0}
        <dt>{t("foam overflow")}</dt><dd>{number.format(vessel.foam.overflow_liters * 1000)} mL</dd>
      {/if}
    {/if}
  </dl>
  {#if boundaryLabel}<small>{t(boundaryLabel)}</small>{/if}
</section>

<style>
  .readings { padding: .65rem .8rem; }
  header { display: flex; align-items: center; justify-content: space-between; gap: .45rem; }
  button { font: inherit; color: inherit; border: 1px solid var(--edge); border-radius: 8px; background: var(--panel); min-width: 32px; min-height: 32px; cursor: pointer; }
  dl { display: grid; grid-template-columns: minmax(0, 1fr) auto; gap: .45rem .7rem; margin: .55rem 0 0; }
  dt { color: var(--dim); overflow-wrap: anywhere; }
  dd { margin: 0; text-align: end; font-variant-numeric: tabular-nums; }
  small { display: block; color: var(--dim); margin-top: .5rem; }
</style>
