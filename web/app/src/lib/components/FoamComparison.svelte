<script lang="ts">
  import { knownGlass } from "../glassware";
  import type { SceneVessel } from "../host/EngineHost";
  import { formatLocale, t } from "../i18n.svelte";

  type Sample = Pick<SceneVessel, "id" | "label" | "boundary" | "foam">;
  let { vessels }: { vessels: readonly Sample[] } = $props();

  // Compare the current scene, including a restored or draining head. A
  // transient drawing of a crest has no height in physical units.
  const rows = $derived(vessels.flatMap(({ id, label, boundary, foam }) =>
    foam && foam.volume_liters > 0
      ? [{ id, capacity: label.startsWith("flask_") ? knownGlass(label)?.capacity_ml : undefined, mouth: knownGlass(label)?.mouthMm, height: foam.height_cm,
          outside: boundary === "open" ? foam.overflow_liters * 1000 : 0 }]
      : []));
  const number = $derived(new Intl.NumberFormat(formatLocale(), { maximumFractionDigits: 1 }));
  const reading = (value: number) => value > 0 && value < 0.1
    ? `< ${number.format(0.1)}`
    : number.format(value);
</script>

{#if rows.length > 1}
  <div class="foam-comparison">
    <table aria-label={t("Current foam by vessel")}>
      <thead>
        <tr>
          <th scope="col">{t("Vessel")}</th>
          <th scope="col" aria-label={t("Mouth diameter (model)")} title={t("Mouth diameter (model)")}>{t("Mouth Ø")}</th>
          <th scope="col">{t("Foam inside")}</th>
          <th scope="col">{t("Foam outside")}</th>
        </tr>
      </thead>
      <tbody>
        {#each rows as row (row.id)}
          <tr data-vessel={row.id}>
            <th scope="row">v{row.id + 1}{#if row.capacity} · {Math.round(row.capacity)} mL{/if}</th>
            <td>{row.mouth ? `≈ ${Math.round(row.mouth)} mm` : "—"}</td>
            <td>{reading(row.height)} cm</td>
            <td>{reading(row.outside)} mL</td>
          </tr>
        {/each}
      </tbody>
    </table>
  </div>
{/if}

<style>
  /* The bench itself pans. Keep all the readings together on narrow screens
     without stretching the glass captions or clipping the controls below. */
  .foam-comparison {
    flex: none;
    max-height: 7rem;
    overflow: auto;
    border-block-start: 1px solid var(--edge);
    background: var(--surface);
    color: var(--ink);
  }
  table {
    width: 100%;
    max-width: 35rem;
    margin-inline: auto;
    border-spacing: 0;
    font-size: .79rem;
    font-variant-numeric: tabular-nums;
    line-height: 1.25;
    text-align: center;
  }
  th, td { padding: .14rem .25rem; }
  thead th {
    position: sticky;
    top: 0;
    background: var(--surface);
    color: var(--dim);
    font-size: .73rem;
  }
  td { white-space: nowrap; }
  tbody tr:nth-child(odd) { background: color-mix(in srgb, var(--instrument) 6%, var(--surface)); }
  tbody th { color: var(--instrument); }
</style>
