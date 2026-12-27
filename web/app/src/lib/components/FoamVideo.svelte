<script lang="ts">
  import { onDestroy } from "svelte";
  import { t, formatLocale } from "../i18n.svelte";
  import { measureFrame, videoRecording, type FrameMark, type VideoRecording } from "../foamVideo";

  let { vessel, insideCm, start, onrecord }: {
    vessel: string; insideCm: number; start: number;
    onrecord: (clip: VideoRecording | null) => void;
  } = $props();

  let video = $state<HTMLVideoElement>();
  let url = $state("");
  let problem = $state(false);
  let width = $state(0), height = $state(0), duration = $state(0);
  let position = $state(0), ready = $state(false);
  let offset = $state<number | undefined>(0);
  let source = $state(""), conditions = $state("");
  let marks = $state.raw<FrameMark[]>([]);
  let visibility = $state("");
  const names = $derived([t("Inside rim"), t("Inside base"), t("Liquid surface"), t("Foam top")]);
  let px = $state<(number | undefined)[]>([]);
  let cursor = $state(0);
  const fmt = $derived(new Intl.NumberFormat(formatLocale(), { maximumFractionDigits: 3 }));
  const scale = $derived({ width, height, insideCm, offsetS: offset ?? NaN, rimY: px[0]!, baseY: px[1]! });
  const frame = $derived({ videoSeconds: position, liquidY: px[2]!, foamY: px[3]!,
    overflow: visibility ? visibility === "yes" : undefined });
  const preview = $derived(ready ? measureFrame(scale, frame) : null);
  const taken = $derived(marks.some(f => f.videoSeconds === position));
  const result = $derived(videoRecording(vessel, source, conditions, scale, marks));
  $effect(() => onrecord(result));

  function load(file?: File) {
    if (!file) return;
    if (url) URL.revokeObjectURL(url);
    ready = problem = false;
    width = height = duration = position = cursor = 0;
    marks = [];
    px = [];
    source = conditions = visibility = "";
    offset = 0;
    url = URL.createObjectURL(file);
  }
  onDestroy(() => { if (url) URL.revokeObjectURL(url); });

  function metadata(v: HTMLVideoElement) {
    width = v.videoWidth;
    height = v.videoHeight;
    if (!width || !height || !Number.isFinite(v.duration) || v.duration <= 0) {
      problem = true;
      return;
    }
    duration = v.duration;
    v.currentTime = 0;
  }
  function seek(t: number) {
    if (!video || !Number.isFinite(t) || !duration) return;
    ready = false;
    position = Math.min(duration, Math.max(0, t));
    video.currentTime = position;
    px = px.slice(0, 2);
    if (cursor > 1) cursor = 2;
    visibility = "";
  }
  function place(event: MouseEvent & { currentTarget: HTMLButtonElement }) {
    if (!ready) return;
    if (!event.detail) {
      event.currentTarget.closest(".ruler")?.querySelectorAll<HTMLInputElement>(".level-input input")[cursor]?.focus();
      return;
    }
    const rect = event.currentTarget.getBoundingClientRect();
    px[cursor] = Math.round((event.clientY - rect.top) * height / rect.height);
    if (cursor < 3) cursor++;
  }
  function add() {
    if (!preview || taken || marks.length >= 1000) return;
    marks = [...marks, frame].sort((a, b) => a.videoSeconds - b.videoSeconds);
    cursor = 2;
  }
</script>

<section class="ruler">
  <p>{t("Choose a fixed side view. The video stays on this device.")}</p>
  <input type="file" accept="video/*" aria-label={t("Local video")} onchange={e => load(e.currentTarget.files?.[0])} />
  {#if problem}
    <p role="alert">{t("Cannot read this video. Try another clip or paste CSV.")}</p>
  {:else if url}
    <div class="pair">
      <label>{t("Clip ID")}<input type="text" maxlength="160" bind:value={source} /></label>
      <label>{t("Run conditions")}<input type="text" maxlength="500" bind:value={conditions} /></label>
    </div>
    <p>{t("Tap the four levels in order. Use the inside height of the same vessel.")} · {fmt.format(insideCm)} cm</p>
    {#key url}
      <div class="frame" style:width={height ? `min(100%, ${40 * width / height}dvh)` : "100%"}>
        <video muted playsinline preload="auto" src={url} bind:this={video}
          onloadedmetadata={e => metadata(e.currentTarget)}
          onseeked={e => {
            if (e.currentTarget === video && !video.seeking) {
              position = video.currentTime;
              ready = true;
            }
          }}
          onerror={e => { if (e.currentTarget === video) problem = true; }}></video>
        <button type="button" class="place" onclick={place} disabled={!ready} aria-label={names[cursor]}>
          {#each px as y, i}
            {#if y !== undefined && y >= 0 && y <= height}
              <span class:level={i > 1} style:top={100 * y / height + "%"}><b>{i + 1}</b></span>
            {/if}
          {/each}
        </button>
      </div>
    {/key}
    {#if duration}
      <div class="seek">
        <input type="range" min="0" max={duration} step="0.001" value={position}
          aria-label={t("Seek video")} oninput={e => seek(e.currentTarget.valueAsNumber)} />
        <input type="number" min="0" max={duration} step="any" value={+position.toFixed(5)}
          aria-label={t("Video time")} onchange={e => seek(e.currentTarget.valueAsNumber)} /> s
      </div>
      <div class="pair levels">
        {#each names as name, i}
          <div class="level-input">
            <button type="button" disabled={i < 2 && !!marks.length} aria-pressed={cursor === i}
              onclick={() => cursor = i}>{i + 1} · {name}</button>
            <input type="number" min="0" max={height} step="1" aria-label={name + " (px)"}
              bind:value={px[i]} disabled={!ready || (i < 2 && !!marks.length)} />
          </div>
        {/each}
      </div>
      <p>{t("Mark at least two frames. The offset adds to video time to give vessel time.")}</p>
      <div class="pair">
        <label>{t("Clock offset")} (s)<input type="number" step="any" bind:value={offset} /></label>
        <button type="button" disabled={!ready} onclick={() => offset = start - position}>
          {t("Align here with first reading")} · {fmt.format(start)} s
        </button>
      </div>
      <div class="pair">
        <label>{t("Visible overflow")}
          <select bind:value={visibility}>
            <option value="">{t("Unknown")}</option>
            <option value="no">{t("No")}</option>
            <option value="yes">{t("Yes")}</option>
          </select>
        </label>
        <button type="button" class="add-frame" disabled={!preview || taken || marks.length >= 1000} onclick={add}>
          {t("Add reading")}
          {#if preview}<br />{fmt.format(preview.seconds)} s · {fmt.format(preview.heightCm)} cm{/if}
        </button>
      </div>
      {#if ready && !preview && names.every((_, i) => px[i] !== undefined)}
        <p role="status">{t("Check the level order and vessel time.")}</p>
      {/if}
      {#if marks.length}
        <strong>{t("Video → vessel time")} · {marks.length} / 1,000</strong>
        <div class="entries">
          {#each marks as mark (mark.videoSeconds)}
            {@const point = measureFrame(scale, mark)}
            <div class="entry">
              <button type="button" onclick={() => {
                seek(mark.videoSeconds);
                px[2] = mark.liquidY; px[3] = mark.foamY;
                visibility = mark.overflow === undefined ? "" : mark.overflow ? "yes" : "no";
              }}>{fmt.format(mark.videoSeconds)} s → {point ? fmt.format(point.seconds) : "—"} s ·
                {point ? fmt.format(point.heightCm) : "—"} cm</button>
              <button type="button" onclick={() => marks = marks.filter(f => f !== mark)}>{t("Remove")}</button>
            </div>
          {/each}
        </div>
        {#if marks.length >= 2 && !result}
          <p role="status">{t("Include the clip ID, conditions and nonnegative vessel times.")}</p>
        {/if}
      {/if}
    {/if}
  {/if}
</section>

<style>
  .ruler { display: grid; grid-template-columns: minmax(0, 1fr); gap: .65rem; margin-block: .8rem; }
  p { color: var(--dim); margin: 0; }
  [role="alert"], [role="status"] { color: var(--warning); }
  input, button, select { font: inherit; color: var(--ink); background: var(--surface); padding: .38rem;
    box-sizing: border-box; border: 1px solid var(--edge); border-radius: .45rem; width: 100%; min-width: 0; }
  input, select { font-size: 16px; }
  button, select, [type=file] { cursor: pointer; }
  button:disabled, input:disabled { opacity: .63; cursor: default; }
  button[aria-pressed=true], .add-frame { background: var(--surface-raised); border-color: var(--instrument); color: var(--instrument); font-weight: 600; }
  .pair { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: .5rem; }
  label { display: flex; flex-direction: column; justify-content: space-between; gap: .2rem; }
  .frame { position: relative; margin-inline: auto; overflow: hidden; border-radius: .5rem; }
  video { display: block; width: 100%; }
  .place { position: absolute; inset: 0; padding: 0; border: none; background: transparent; cursor: crosshair; }
  .place span { position: absolute; left: 0; width: 100%; margin-top: -1px; border-top: 2px solid var(--glass-specular); box-shadow: 0 0 1px 1px var(--spectrum-field); }
  .place .level { border-color: var(--spectrum-yellow); }
  b { position: absolute; z-index: 1; left: 0; top: -.7em; color: var(--glass-specular); background: var(--spectrum-field); padding-inline: .35rem; }
  .level b { left: auto; right: 0; color: var(--spectrum-yellow); }
  .seek { display: grid; grid-template-columns: 1fr 5.2rem auto; align-items: center; gap: .25rem; }
  [type=range] { padding: 0; accent-color: var(--instrument); }
  .level-input { display: grid; grid-template-columns: 1fr 4.5rem; gap: .2rem; }
  .level-input input { padding: .2rem; text-align: center; }
  .entries { max-height: 8.5rem; overflow: auto; }
  .entry { display: grid; grid-template-columns: 1fr auto; gap: .25rem; margin-block: .2rem; }
  @media (max-width: 480px) { .levels { grid-template-columns: 1fr; gap: .25rem; } }
</style>
