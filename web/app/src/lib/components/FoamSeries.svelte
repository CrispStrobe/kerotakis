<script lang="ts">
  import { t, formatLocale } from "../i18n.svelte";
  import { minutes, series, source, pooledError } from "../foamSeries";

  let index = $state(10);
  const row = $derived(series[index]!);
  const formatter = $derived(new Intl.NumberFormat(formatLocale(), {maximumFractionDigits: 3}));
  const fmt = (n: number) => formatter.format(n);
  const px = (min: number) => 8 + 28 * min;
  const peak = $derived(Math.max(...row.heights, ...row.forecasts.flatMap(f => [f.linear, f.exponential])));
  const py = (mm: number) => 102 - 94 * mm / peak;
  const models = ["exponential", "linear", "persistence"] as const;
  const labels = $derived([t("Exponential"), t("Linear"), t("Last reading")]);
</script>

<details>
  <summary>{t("Test foam predictions")}</summary>
  <p>{t("Shaken suspensions · foam height in mm. Fit at 0, 1 and 3 min. Check at 5 and 10 min.")}</p>
  <label>{t("Foam sample")}
    <select bind:value={index}>
      {#each series as item, i}
        <option value={i}>#{i + 1} · {fmt(item.heights[0]!)} → {fmt(item.heights[4]!)} mm</option>
      {/each}
    </select>
  </label>
  <svg viewBox="0 0 300 110" aria-hidden="true">
    <rect x={px(3)} width="196" y="0" height="102" fill="currentColor" opacity=".06"/>
    <path d="M8 5 V102 H292" fill="none" stroke="currentColor" opacity=".35"/>
    {#each minutes as time, i}
      <circle cx={px(time)} cy={py(row.heights[i]!)} r="3" fill="currentColor"/>
    {/each}
    {#each row.forecasts as f}
      <circle cx={px(f.time)} cy={py(f.exponential)} r="5" stroke="currentColor" fill="none"/>
      <path d="M-4 -4 L4 4 M-4 4 L4 -4" transform={"translate(" + px(f.time) + " " + py(f.linear) + ")"} stroke="currentColor"/>
    {/each}
  </svg>
  <div>● {t("Measured")} · ○ {labels[0]} · × {labels[1]}</div>
  <p>{minutes.slice(0,3).map((m,i) => m + " min · " + fmt(row.heights[i]!) + " mm").join(" / ")}</p>
  <table>
    <thead><tr><th>mm</th><th>5 min</th><th>10 min</th><th title={t("Root mean square error")}>RMSE</th></tr></thead>
    <tbody>
      <tr><th>{t("Measured")}</th>{#each row.forecasts as f}<td>{fmt(f.measured)}</td>{/each}<td>—</td></tr>
      {#each models as key, i}
        <tr><th>{labels[i]}</th>{#each row.forecasts as f}<td>{fmt(f[key])}</td>{/each}<td>{fmt(row.rmse[key])}</td></tr>
      {/each}
    </tbody>
  </table>
  {#if row.rate === 0}
    <p>{t("No exponential decay fit. The last reading replaces each unavailable prediction.")}</p>
  {/if}
  <p>{t("Lower RMSE means smaller errors on the two later readings. These samples are not peroxide foams.")}</p>
  <table>
    <caption>{t("Prediction errors across samples")}</caption>
    <thead><tr><th>RMSE · mm</th><th>1–14</th><th>{t("Without")} #{index + 1}</th></tr></thead>
    <tbody>{#each models as key, i}
      <tr><th>{labels[i]}</th><td>{fmt(pooledError(key))}</td><td>{fmt(pooledError(key, index))}</td></tr>
    {/each}</tbody>
  </table>
  <a href={source} target="_blank" rel="noopener noreferrer">EP 4 082 524 A1 · §0150 ↗</a>
</details>

<style>
  details { border-top: 1px solid var(--edge); padding-top: .5rem; }
  summary { cursor: pointer; font-weight: 600; }
  svg, table { width: 100%; }
  select { max-width: 100%; font: inherit; background: var(--panel-raised); color: inherit; min-height: 34px; }
  th, td { padding: .18rem; border-bottom: 1px solid var(--edge); text-align: right; overflow-wrap: anywhere; }
  th:first-child { text-align: left; }
  a { color: inherit; }
</style>
