<script lang="ts">
  import { untrack } from "svelte";
  import { decayEstimate } from "../foamDecay";
  import { parseProfile } from "../vesselProfile";
  import { knownGlass } from "../glassware";
  import { formatLocale, t } from "../i18n.svelte";
  import { recordFoam, tracePath, type FoamTrace } from "../foamTrace";
  import { compareFoam, readRecording, type Reading } from "../foamResiduals";
  import type { SceneVessel } from "../host/EngineHost";
  import type { VideoRecording } from "../foamVideo";
  import FoamVideo from "./FoamVideo.svelte";

  let { vessels, commands, position }: {
    vessels: readonly SceneVessel[];
    commands: readonly string[];
    position: number;
  } = $props();

  let traces = $state.raw<FoamTrace[]>([]);
  let dialog: HTMLDialogElement;
  let active = $state.raw<FoamTrace | null>(null);
  let log = $state.raw<string[]>([]);
  let csv = $state("");
  let useVideo = $state(false);
  let clip = $state.raw<VideoRecording | null>(null);
  let drainage = $state(false);
  const decay = $derived(useVideo && drainage && clip ? decayEstimate(clip) : null);
  let outside = $state(false);
  $effect(() => {
    const next = recordFoam(untrack(() => traces), vessels, position);
    traces = next.filter(trace => knownGlass(trace.label));
  });

  // Freeze both the plot and its provenance while a recording is aligned.
  function open(trace: FoamTrace) {
    active = trace;
    log = commands.slice(0, position);
    csv = "";
    useVideo = false;
    drainage = false;
    clip = null;
    outside = false;
    dialog.showModal();
  }
  const glass = $derived(active ? knownGlass(active.label) : undefined);
  const input = $derived(active && glass && csv.trim()
    ? readRecording(csv, active.label, glass.heightCm) : null);
  const observation = $derived(useVideo ? clip : input?.value);
  const report = $derived(active && observation ? compareFoam(active, observation) : null);
  const error = $derived(report || !(useVideo ? clip : input) ? "" :
    !useVideo && input?.issue === "shape" ? t("The vessel does not match this run.") :
    !useVideo && input?.issue === "metadata" ? t("Include the source, conditions and vessel.") :
    !useVideo && input?.issue === "rows" ? t("Check the header, units and increasing times.") :
    t("At least two readings must overlap the model clock."));
  const fmt = $derived(new Intl.NumberFormat(formatLocale(), { maximumFractionDigits: 3 }));
  const number = (v: number | null) => v === null ? "—" : fmt.format(v);
  const interval = (range: number[] | null) => range ? range.map(number).join(" – ") : "—";

  const plot = $derived.by(() => {
    if (!active) return null;
    const points = tracePath(active.points);
    const first = points[0]!.seconds, last = points.at(-1)!.seconds;
    const value = (p: Reading) => outside ? p.outsideMl : p.heightCm;
    const observed = report?.rows.map(r => r.actual).filter(p => value(p) !== null) ?? [];
    const peak = Math.max(.001, ...[...points, ...observed].map(p => value(p) ?? 0));
    const x = (p: Reading) => 8 + 344 * (p.seconds - first) / (last - first || 1);
    const y = (p: Reading) => 116 - 106 * (value(p) ?? 0) / peak;
    return {
      line: points.map(p => x(p).toFixed(2) + "," + y(p).toFixed(2)).join(" "),
      dots: observed.map(p => ({ x: x(p), y: y(p) })),
      first, last, peak, firstY: y(points[0]!),
    };
  });

  function save() {
    if (!active || !glass) return;
    const file = {
      format: "kerotakis-foam-1", calibrated: false,
      glassware: { profile: parseProfile(active.label), capacityMl: glass.capacity_ml, insideCm: glass.heightCm, mouthMm: glass.mouthMm },
      units: { seconds: "s", heightCm: "cm", outsideMl: "mL" },
      decayEstimate: decay,
      commands: log, model: active, observation: observation ?? null, comparison: report,
    };
    const blob = new Blob([JSON.stringify(file, null, 2) + "\n"], { type: "application/json" });
    const url = URL.createObjectURL(blob);
    const a = document.createElement("a");
    a.href = url;
    a.download = "foam-v" + (active.id + 1) + ".json";
    a.click();
    setTimeout(() => URL.revokeObjectURL(url), 30000);
  }
</script>

{#if traces.length}
  <div class="foam-traces">
    {#each traces as trace (trace.id)}
      <button type="button" class="open-trace" onclick={() => open(trace)}>
        {t("Foam over time")} · v{trace.id + 1}
      </button>
    {/each}
  </div>
{/if}
<dialog bind:this={dialog} aria-label={t("Foam over time")} onkeydown={(event) => event.stopPropagation()}
  onclose={() => { active = null; csv = ""; clip = null; log = []; }}>
  {#if active && glass && plot}
    <header>
      <h2>{t("Foam over time")} · v{active.id + 1}</h2>
      <button type="button" onclick={() => dialog.close()}>{t("Close")}</button>
    </header>
    <p>{active.label} · Ø {number(glass.mouthMm)} mm · {glass.capacity_ml} mL</p>
    <div class="switch">
      <button type="button" aria-pressed={!outside} onclick={() => (outside = false)}>{t("Foam inside")} · cm</button>
      <button type="button" aria-pressed={outside} onclick={() => (outside = true)}>{t("Foam outside")} · mL</button>
    </div>
    <figure>
      <figcaption>{number(plot.peak)} {outside ? "mL" : "cm"}</figcaption>
      <svg viewBox="0 0 360 124" role="img" aria-label={outside ? t("Foam outside") : t("Foam inside")}>
        <path d="M8 10H352 M8 63H352 M8 116H352" stroke="var(--edge)" />
        <polyline points={plot.line} stroke="var(--instrument)" stroke-width="2.3" fill="none" stroke-linejoin="round" />
        {#if active.points.length === 1}<circle cx="8" cy={plot.firstY} r="3" fill="var(--instrument)" />{/if}
        {#each plot.dots as p}
          <circle cx={p.x} cy={p.y} r="3" fill="var(--surface)" stroke="var(--ink)" stroke-width="1.5" />
        {/each}
      </svg>
      <footer><span>{number(plot.first)} s</span><span>{t("Model line · observed points")}</span><span>{number(plot.last)} s</span></footer>
    </figure>
    {#if active.points.length < 2}
      <p>{t("Advance the clock and reopen to see drainage.")}</p>
    {/if}
    {#if active.truncated}<p>{t("Showing the last 1,000 samples.")}</p>{/if}
    <details>
      <summary>{t("Model readings")} ({tracePath(active.points).length})</summary>
      <div class="samples">
        <table>
          <thead><tr><th>s</th><th>{t("Foam inside")} · cm</th><th>{t("Foam outside")} · mL</th></tr></thead>
          <tbody>{#each tracePath(active.points) as p}<tr><td>{number(p.seconds)}</td><td>{number(p.heightCm)}</td><td>{number(p.outsideMl)}</td></tr>{/each}</tbody>
        </table>
      </div>
    </details>
    <details>
      <summary>{t("Compare a recording")}</summary>
      <div class="switch method">
        <button type="button" aria-pressed={!useVideo} onclick={() => useVideo = false}>CSV</button>
        <button type="button" class="video-mode" aria-pressed={useVideo} onclick={() => useVideo = true}>{t("Local video")}</button>
      </div>
      <div hidden={!useVideo}>
        <FoamVideo vessel={active.label} insideCm={glass.heightCm} start={plot.first} onrecord={value => { clip = value; drainage = false; }} />
      </div>
      {#if useVideo && clip}
        <label><input type="checkbox" bind:checked={drainage} />
          {t("All marks are after gas production stopped, with no further additions.")}
        </label>
        {#if decay}
          <p>{t("Estimated foam volume half-life")} · {number(decay.halfLifeSeconds)} s</p>
          <p class="marker-range">
            {t("Half-life with ±1 pixel per surface")} ·
            {#if decay.markerRange.maxSeconds === null}
              ≥ {number(decay.markerRange.minSeconds)} s · {t("No finite upper bound")}
            {:else}
              {interval([decay.markerRange.minSeconds, decay.markerRange.maxSeconds])} s
            {/if}
          </p>
          <p>{t("Fit frames")} · {decay.training.length} · {t("Held-out frames")} · {decay.holdout.length}</p>
          <p>{t("Root mean square error")} · {t("Exponential")} {number(decay.rmseMl)} mL
            · {t("Linear")} {number(decay.linearRmseMl)} mL
            · {t("Last reading")} {number(decay.persistenceRmseMl)} mL</p>
          <small>{t("Same clip only. This estimate does not change the simulation.")}</small>
        {:else if drainage}
          <p role="status">{t("Mark at least six clear, declining levels below the rim. Set visible overflow to No for every frame.")}</p>
        {/if}
      {/if}
      {#if !useVideo}
        <p>{t("Paste CSV in vessel time. Use decimal points. Leave unknown overflow blank.")}</p>
        <textarea aria-label={t("Recorded readings")} maxlength="100000" rows="6" spellcheck="false" bind:value={csv}
          placeholder={`# source=…\n# conditions=…\n# vessel=${active.label}\ntime_s,height_cm,outside_ml`}></textarea>
      {/if}
      {#if error}<p role="status">{error}</p>{/if}
      {#if report}
        <table>
          <thead><tr><th></th><th>{t("Predicted")}</th><th>{t("Observed")}</th></tr></thead>
          <tbody>
            <tr><th>{t("First overflow")} · s</th><td>{interval(report.predicted.rimIntervalS)}</td><td>{interval(report.measured.rimIntervalS)}</td></tr>
            <tr><th>{t("Peak height")} · cm</th><td>{number(report.predicted.peakCm)}</td><td>{number(report.measured.peakCm)}</td></tr>
            <tr><th>{t("Time from peak to half height")} · s</th><td>{number(report.predicted.halfHeightS)}</td><td>{number(report.measured.halfHeightS)}</td></tr>
          </tbody>
        </table>
        <p>{t("Root mean square error")} · {number(report.heightRmseCm)} cm
          {#if report.outsideRmseMl !== null} · {number(report.outsideRmseMl)} mL{/if}</p>
        <p>{t("Matched readings")} {report.rows.length} · {t("Outside time range")} {report.excluded}</p>
      {/if}
    </details>
    <button class="save-trace" type="button" disabled={useVideo ? !clip : !!error} onclick={save}>{t("Export readings")} · JSON</button>
  {/if}
</dialog>

<style>
  .foam-traces { display: flex; flex: none; flex-wrap: nowrap; gap: .45rem; overflow-x: auto; padding: .23rem .5rem; justify-content: safe center; }
  button, summary { cursor: pointer; font: inherit; }
  button { color: var(--ink); background: var(--surface); padding: .4rem .65rem; border: 1px solid var(--edge); border-radius: .55rem; }
  .open-trace { color: var(--instrument); font-size: .79rem; white-space: nowrap; padding-block: .25rem; }
  button[aria-pressed=true], .save-trace { border-color: var(--instrument); background: color-mix(in srgb, var(--instrument) 10%, var(--surface)); }
  button:disabled { opacity: .6; }
  dialog { width: min(94vw, 32rem); max-height: 88dvh; padding: 1rem; border-radius: 1rem; color: var(--ink); background: var(--surface); border: 1px solid var(--edge); font-size: .87rem; box-sizing: border-box; font-variant-numeric: tabular-nums; }
  dialog::backdrop { background: var(--scrim); }
  header, footer, .switch { display: flex; align-items: center; justify-content: space-between; gap: .35rem; }
  dialog { overflow-wrap: anywhere; hyphens: auto; }
  h2 { font-size: 1.1rem; margin: 0; }
  .switch button { flex: 1; min-width: 0; }
  .method { margin-top: .75rem; }
  figure { margin: 1rem 0; font-size: .76rem; color: var(--dim); }
  svg { width: 100%; display: block; }
  details { border-top: 1px solid var(--edge); padding: .65rem 0; }
  summary { font-weight: 600; }
  .samples { max-height: 9rem; overflow: auto; }
  table { width: 100%; text-align: right; border-collapse: collapse; }
  th, td { padding: .32rem; border-bottom: 1px solid var(--edge); }
  th:first-child { text-align: left; }
  textarea { width: 100%; box-sizing: border-box; background: var(--surface); color: var(--ink); border: 1px solid var(--edge); border-radius: .35rem; padding: .5rem; font-size: 16px; }
  .save-trace { width: 100%; margin-top: .5rem; }
  @media (max-width: 420px) {
    dialog { padding: .7rem; }
    th, td { padding-inline: .18rem; }
    footer span:nth-child(2) { text-align: center; flex: 1; }
  }
</style>
