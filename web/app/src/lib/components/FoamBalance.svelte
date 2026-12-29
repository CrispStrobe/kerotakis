<script lang="ts">
  import { t, formatLocale } from "../i18n.svelte";
  import { knownGlass, glassFor } from "../glassware";
  import { replayFoam, replaySecond, resistance } from "../foamBalance";
  import { soap, times } from "../oxygenCurve";

  let { label, liquidMl, volumes, seconds = $bindable(240), open }: {
    label?: string; liquidMl?: number; volumes: number[]; seconds: number; open: boolean;
  } = $props();
  const id = $props.id();
  let capture = $state(85), life = $state(180), drain = $state(90), temp = $state(25);
  let nearRim = $state(false), playing = $state(false);
  const number = $derived(new Intl.NumberFormat(formatLocale(), {maximumSignificantDigits: 3}));
  const fmt = (n: number) => number.format(n);
  const selected = $derived(label ? knownGlass(label) : undefined);
  const g = $derived(selected ?? glassFor("beaker"));
  const valid = $derived(selected && liquidMl && liquidMl > 0 && liquidMl <= g.capacity_ml);
  const fill = $derived(nearRim ? .99*g.capacity_ml : valid ? liquidMl! : .5*g.capacity_ml);
  const frames = $derived(replayFoam(times,volumes,{glass:g, liquidMl:fill, capture:capture/100,
    halfLife:life, drainage:drain, kelvin:temp+273.15, gasFraction:soap.gasFraction})!);
  const f = $derived(frames[seconds]!);
  const y = (mm: number) => g.by-mm*g.fh/(10*g.heightCm);
  const pitch = $derived(2.4+3.6*Math.max(0,1-f.wetness*10));
  const wallPath = $derived("M"+(50+g.sections.at(-1)!.b/2+1)+" "+g.rimY+" "+
    [...g.sections].reverse().map(s => "L"+(50+s.a/2+1)+" "+(g.by-s.base)).join(" "));
  const still = typeof matchMedia === "undefined" ? null : matchMedia("(prefers-reduced-motion: reduce)");
  let reduce = $state(still?.matches ?? false);
  $effect(() => {
    const update = () => { reduce = !!still?.matches; if (reduce) playing = false; };
    still?.addEventListener("change",update);
    return () => still?.removeEventListener("change",update);
  });
  $effect(() => {
    if (!playing || !open || reduce) return;
    let epoch: number | undefined, start = 0, handle: number;
    const tick = (now: number) => {
      if (epoch === undefined) { epoch = now; start = seconds; }
      seconds = replaySecond(start,epoch,now,frames.length-1);
      if (seconds === 240) playing = false;
      else handle = requestAnimationFrame(tick);
    };
    handle = requestAnimationFrame(tick);
    return () => cancelAnimationFrame(handle);
  });
</script>

<p>{t("D · Illustrative drainage and runoff. No change to the bench.")}</p>
<label>{t("Gas captured")} · {capture}%
  <input type="range" min="0" max="100" step="1" bind:value={capture}/>
</label>
<label>{t("Bubble half-life")} · {life} s
  <input type="range" min="1" max="600" step="1" bind:value={life}/>
</label>
<label>{t("Drainage half-life")} · {drain} s
  <input type="range" min="1" max="600" step="1" bind:value={drain}/>
</label>
<label>{t("Gas temperature")} · {temp} °C
  <input type="range" min="0" max="100" step="1" bind:value={temp}/>
</label>
<small>{t("C · Ideal expansion at fixed pressure. Gas readings refer to an assumed 25 °C. Rates stay fixed.")}</small>
<label><input type="checkbox" bind:checked={nearRim}/> {t("Start 99% full")}</label>
<div>{selected ? label : t("Reference beaker")} · {fmt(fill)} / {fmt(g.capacity_ml)} mL</div>
{#if !nearRim && !valid}<small>{t("No usable liquid level. Showing half capacity.")}</small>{/if}
<svg viewBox={`${50-g.iw/2-14} ${g.rimY-14} ${g.iw+28} ${g.fh+26}`} aria-hidden="true">
  <defs>
    <clipPath id={id+"glass"}><path d={g.inner}/></clipPath>
    <pattern id={id+"cells"} width={pitch} height={pitch} patternUnits="userSpaceOnUse">
      <circle cx={pitch/2} cy={pitch/2} r={pitch*.47} stroke="var(--instrument)" fill="var(--surface)" stroke-width=".45"/>
    </pattern>
  </defs>
  <g clip-path={"url(#"+id+"glass)"}>
    <rect x={50-g.iw/2} width={g.iw} y={y(f.surface)} height={g.by-y(f.surface)} fill="var(--instrument)" opacity=".65"/>
    <rect x={50-g.iw/2} width={g.iw} y={y(f.top)} height={y(f.surface)-y(f.top)} fill={"url(#"+id+"cells)"}/>
  </g>
  <path d={g.glass} stroke="currentColor" fill="none" stroke-width=".8"/>
  {#if f.excess > 0}
    <ellipse cx="50" cy={g.rimY} rx={g.sections.at(-1)!.b/2} ry={Math.min(11,Math.sqrt(f.excess)*4)} fill={"url(#"+id+"cells)"}/>
  {/if}
  {#if f.wall+f.outside > 0}
    <path d={wallPath} stroke="var(--instrument)" stroke-linecap="round" fill="none"
      stroke-width={Math.min(6,Math.sqrt(f.wall*20+f.outside))}/>
  {/if}
  {#if f.deposited > 0}
    <ellipse cx={50+g.iw*.33} cy={g.by+3} rx={Math.min(g.iw*.28,24*Math.sqrt(f.deposited))} ry="2" fill="var(--instrument)"/>
  {/if}
</svg>
<div class="controls">
  {#if !reduce}
    <button onclick={() => { if (seconds === 240) seconds = 0; playing = !playing; }}>
      {playing ? t("Pause") : t("Replay")} · 20×
    </button>
  {/if}
  <button onclick={() => { playing=false; capture=100*soap.capture; life=soap.halfLife; drain=90; temp=25; nearRim=false; seconds=240; }}>{t("Reset")}</button>
</div>
<label>{t("Scenario time")} · {seconds} s
  <input type="range" min="0" max="240" step="1" bind:value={seconds} oninput={() => playing=false}/>
</label>
<dl>
  <dt>{t("Foam height")}</dt><dd>{fmt(f.top-f.surface)} mm</dd>
  <dt>{t("Excess above the rim")}</dt><dd>{fmt(f.excess)} mL</dd>
  <dt>{t("Relative flow resistance")}</dt><dd>{fmt(resistance(g))}×</dd>
  <dt>{t("In bubbles")} · O₂</dt><dd>{fmt(f.gas+f.outside)} mL</dd>
  <dt>{t("Uncaptured")} · O₂</dt><dd>{fmt(f.bypass)} mL</dd>
  <dt>{t("Released by collapse")} · O₂</dt><dd>{fmt(f.collapsed)} mL</dd>
  <dt>{t("Liquid in films")}</dt><dd>{fmt(f.film)} mL</dd>
  <dt>{t("Drained inside")}</dt><dd>{fmt(f.drained)} mL</dd>
  <dt>{t("Liquid on wall")}</dt><dd>{fmt(f.wall)} mL</dd>
  <dt>{t("Deposited liquid")}</dt><dd>{fmt(f.deposited)} mL</dd>
</dl>
<style>
  svg { display:block; width:100%; height:155px; margin:.6rem 0; }
  input[type="range"] { width:100%; margin:0; }
  label { display:block; margin:.35rem 0; }
  .controls { display:flex; gap:.4rem; justify-content:center; }
  button { font:inherit; background:var(--panel-raised); color:inherit; min-height:34px; }
  dl { display:grid; grid-template-columns:1fr auto; gap:.25rem; }
  dd { margin:0; text-align:right; }
</style>
