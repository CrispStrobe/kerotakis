<script lang="ts">
  import { t, formatLocale } from "../i18n.svelte";
  import { fitOxygen, oxygen, oxygenChecks, times, trainingCount } from "../oxygenCurve";

  import FoamBalance from "./FoamBalance.svelte";
  let { label, liquidMl }: { label?: string; liquidMl?: number } = $props();
  let index = $state(0);
  let frame = $state(times.length-1);
  let seconds = $state(240);
  let open = $state(false);
  const checks = $derived(oxygenChecks(index));
  const number = $derived(new Intl.NumberFormat(formatLocale(), {maximumSignificantDigits: 4}));
  const fmt = (n: number) => number.format(n);
  const volumes = $derived(oxygen[index]!.ml);
  const fit = $derived(fitOxygen(times,volumes,trainingCount)!);
  const px = (s: number) => 8+284*s/240;
  const py = (ml: number) => 104-96*ml/16;
  const curve = $derived(Array.from({length: 61},(_,i) => px(4*i)+","+py(fit.predict(4*i)!)).join(" "));
</script>

<details bind:open>
  <summary>{t("Oxygen from peroxide")}</summary>
  <p>2 H₂O₂ → 2 H₂O + O₂</p>
  <label>MnO₂
    <select bind:value={index}>
      {#each oxygen as row, i}<option value={i}>{row.mg} mg</option>{/each}
    </select>
  </label>
  <p>{t("First-order fit through 120 s. Shaded region shows later checks.")}</p>
  <div>V(t) ≈ {fmt(fit.a)} (1 − exp(−kt)) mL</div>
  <div>k ≈ {fmt(fit.k)} s⁻¹</div>
  <svg viewBox="0 0 300 114" aria-hidden="true">
    <rect x={px(120)} width="142" y="6" height="98" fill="currentColor" opacity=".08"/>
    <path d="M8 6 V104 H292" fill="none" stroke="currentColor" opacity=".4"/>
    <polyline points={curve} fill="none" stroke="currentColor" stroke-width="2"/>
    {#each times as s,i}
      <circle cx={px(s)} cy={py(volumes[i]!)} r="3" fill="currentColor"/>
    {/each}
    <line x1={px(times[frame]!)} x2={px(times[frame]!)} y1="6" y2="104" stroke="currentColor" stroke-dasharray="3 3"/>
  </svg>
  <div class="ends"><span>0 s</span><span>120 s</span><span>240 s</span></div>
  <label>{t("Reading time")} · {times[frame]} s
    <input type="range" min="0" max={times.length-1} step="1" bind:value={frame} oninput={e => seconds=times[+e.currentTarget.value]!}
      aria-valuetext={times[frame] + " s"} />
  </label>
  <div>● {t("Measured")} · {volumes[frame]} mL O₂</div>
  <div>─ {t("Model estimate")} · {fmt(fit.predict(times[frame]!)!)} mL O₂</div>
  <p>{t("Root mean square error")} · 150–240 s</p>
  <div>{t("Model estimate")} · {fmt(fit.rmse)} mL</div>
  <div>{t("Last reading")} · {fmt(fit.baseline)} mL</div>
  <p>{t("B · Rate range when one early reading is omitted")}<br/>
    {fmt(checks.low)}–{fmt(checks.high)} s⁻¹</p>
  <div>{t("Predict this entire series from the other dose")} · {checks.sourceMg} mg → {oxygen[index]!.mg} mg</div>
  <div>{t("Root mean square error")} · 12 {t("readings")}</div>
  <div>{t("Rate proportional to dose")} · {fmt(checks.scaled)} mL</div>
  <div>{t("Unchanged rate")} · {fmt(checks.unchanged)} mL</div>
  <small>{t("Same worksheet. This comparison does not establish a catalyst law.")}</small><br/>
  <a href="https://hwcchem.pages.dev/class/F570.pdf" target="_blank" rel="noopener noreferrer">{t("Teaching worksheet")} · 37.6 ↗</a>
  <h4>{t("What if bubbles trap the oxygen?")}</h4>
  <p>{t("Uses the recorded gas increments. The worksheet gives no foam heights. Initial settings use the dish soap model.")}</p>
  <FoamBalance {label} {liquidMl} {volumes} {open} bind:seconds />
</details>

<style>
  details { border-top: 1px solid var(--edge); padding-top: .5rem; }
  summary { cursor: pointer; font-weight: 600; }
  .ends { display: flex; justify-content: space-between; }
  svg, input { width: 100%; margin: 0; }
  select { font: inherit; background: var(--panel-raised); color: inherit; min-height: 34px; }
  h4, p { margin: .6rem 0; }
  a { color: inherit; }
</style>
