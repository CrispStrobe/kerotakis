<script lang="ts">
  /** The empty bench's way in (GUI-140): one tap runs a whole small
   * experiment on the real engine, bottle by bottle. */
  import { t } from "../i18n.svelte";
  import { STARTER_GLASSES, starterGlass, type Starter, type StarterChoice, type StarterGlass, type FlaskDimensions } from "../starters";
  import { FLASK_SIZES, flaskFrame, flaskScale, FLASK_LIMITS, KINDS, VESSEL_NAMES, glassFor } from "../glassware";

  import { profileInput, type Wall } from "../vesselProfile";

  const example = () => ({
    enabled: false, material: "pet" as Wall, mm: .3 as number | undefined,
    rows: "0 55\n5 62\n145 62\n170 22\n200 22",
  });
  const outlines = () => [example(), example()] as const;
  let profiles = $state(outlines());
  const previewId = $props.id();
  let choice = $state<StarterChoice>("beaker");
  const presets = (): [FlaskDimensions, FlaskDimensions] => [
    { mouth: 18, neck: 30, shoulder: 45, capacity: 250 },
    { mouth: 36, neck: 30, shoulder: 45, capacity: 250 },
  ];
  let settings = $state(presets());
  let editing = $state<0 | 1>(0);
  const active: 0 | 1 = $derived(choice === "custom_pair" ? editing : 0);
  const designs = $derived(profiles.map(p => p.enabled ? profileInput(p.material, p.mm, p.rows) : undefined));
  const invalid = $derived((choice === "custom" || choice === "custom_pair") &&
    (designs[0] === null || (choice === "custom_pair" && designs[1] === null)));
  const selection = $derived.by((): StarterGlass => {
    const base = starterGlass(choice, settings[0], settings[1]);
    if (typeof base === "string") return base;
    const first = designs[0]?.token ?? base.kinds[0];
    return base.kinds.length === 2 ? { kinds: [first, designs[1]?.token ?? base.kinds[1]] } : { kinds: [first] };
  });
  const frame = $derived(typeof selection === "string" ? 0 : flaskFrame(selection.kinds));
  const fields = $derived([
    { key: "mouth", name: t("Opening diameter") },
    { key: "neck", name: t("Neck length") },
    { key: "shoulder", name: t("Shoulder height") },
  ] as const);

  let {
    starters,
    disabled = false,
    onstart,
    onlessons,
  }: {
    starters: Starter[];
    disabled?: boolean;
    onstart: (starter: Starter, choice: StarterGlass) => void;
    onlessons?: () => void;
  } = $props();
</script>

{#snippet preview(kind: string, i: number)}
  {@const g = glassFor(kind)}
  {@const letter = i === 0 ? "A" : "B"}
  {@const clip = previewId + "-" + i}
  {@const level = g.by - g.fh * g.volumeToHeight(125 / g.capacity_ml)}
  <svg aria-hidden="true" viewBox="0 0 100 138">
    <g transform={`translate(50 127) scale(${flaskScale(kind, frame)}) translate(-50 -127)`}>
    <defs><clipPath id={clip}><path d={g.inner} /></clipPath></defs>
    <path d={g.inner} fill="currentColor" fill-opacity=".08" />
    <g clip-path={`url(#${clip})`}>
      <rect x="0" y={level} width="100" height={g.by - level} fill="currentColor" fill-opacity=".32" />
      <path d={`M 0 ${level} H 100`} stroke="currentColor" stroke-width="2" />
    </g>
    <path d={g.glass} stroke="currentColor" stroke-linejoin="round" stroke-width="3" fill="none" />
    <path d={`M ${g.rimInset - 2} ${g.rimY} h ${104 - g.rimInset * 2}`} stroke="currentColor" stroke-width="3" stroke-linecap="round" />
    </g>
  </svg>
  <span>{letter} · {Math.round(g.capacity_ml)} mL<br />Ø {Math.round(g.mouthMm)} mm</span>
{/snippet}

<section class="starters" class:shaping={typeof selection !== "string"} aria-label={t("Try one")}>
  {#if starters.length}
    <h3>{t("Try one")}</h3>
    <select aria-label={t("Vessel")} bind:value={choice} {disabled}>
      {#each STARTER_GLASSES as kind (kind)}
        <option value={kind}>{t(VESSEL_NAMES[kind])} · Ø {Math.round(KINDS[kind]!.mouthMm)} mm</option>
      {/each}
      <option value="pair">{t("Compare both flasks")}</option>
      <option value="custom">{t("Design a flask")}</option>
      <option value="custom_pair">{t("Compare two designs")}</option>
    </select>
    {#if typeof selection !== "string"}
      <fieldset class="profiles" {disabled}>
        <legend>{t("Flask shape")}</legend>
        <div class="previews">
          {#each selection.kinds as kind, i (i)}
            {@const letter = i === 0 ? "A" : "B"}
            {#if choice === "custom_pair"}
              <button type="button" class="preview" data-flask-index={i} aria-pressed={i === active}
                aria-label={t("Edit flask {letter}, opening {size} mm", { letter, size: Math.round(glassFor(kind).mouthMm) }) + " · " + Math.round(glassFor(kind).capacity_ml) + " mL"}
                onclick={() => (editing = i === 0 ? 0 : 1)}>
                {#if designs[i] === null}{letter} · {t("Check dimensions")}{:else}{@render preview(kind, i)}{/if}
              </button>
            {:else}
              <div class="preview">{#if invalid}{t("Check dimensions")}{:else}{@render preview(kind, i)}{/if}</div>
            {/if}
          {/each}
        </div>
        <div class="guide">{t("Preview at 125 mL")}</div>
        <label class="outline-option">
          <span>{t("Use a bottle profile")}</span>
          <input type="checkbox" bind:checked={profiles[active].enabled} />
        </label>
        {#if profiles[active].enabled}
          <label class="size">
            <span>{t("Wall material")}</span>
            <select bind:value={profiles[active].material}>
              <option value="pet">PET</option><option value="glass">{t("Borosilicate glass")}</option>
            </select>
          </label>
          <label class="size">
            <span>{t("Wall thickness")} · mm</span>
            <input type="number" step="0.1" min="0.1" max="3" bind:value={profiles[active].mm} />
          </label>
          <label class="outline">
            <span>{t("Height and inside diameter in mm, one pair per line")}</span>
            <textarea rows="5" spellcheck="false" maxlength="240" bind:value={profiles[active].rows}></textarea>
          </label>
          <small>{t("Illustrative profile. Replace with your measurements.")}</small>
          {#if designs[active] === null}
            <p role="status">{t("Use 2–12 increasing heights from 0 to a rim at 100–300 mm. Use whole mm, diameters 12–100 mm, width up to 79% of height, capacity 150–1500 mL and walls 0.1–3 mm.")}</p>
          {/if}
        {:else}
        <label class="size">
          <span>{t("Capacity and inside height")}</span>
          <select data-flask-size bind:value={settings[active].capacity}>
            {#each Object.entries(FLASK_SIZES) as [ml, mm]}
              <option value={Number(ml)}>{ml} mL · {mm} mm</option>
            {/each}
          </select>
        </label>
        {#each fields as field (field.key)}
          {@const limits = FLASK_LIMITS[field.key]}
          <label>
            <span>{field.name}</span>
            <strong>{settings[active][field.key]} mm</strong>
            <input type="range" min={limits[0]} max={limits[1]} step="1" data-dimension={field.key}
              aria-label={t("Flask {letter} · {dimension}", { letter: active === 0 ? "A" : "B", dimension: field.name })}
              aria-valuetext={`${settings[active][field.key]} mm`}
              bind:value={settings[active][field.key]} />
          </label>
        {/each}
        {/if}
        <button type="button" class="reset" onclick={() => { settings = presets(); profiles = outlines(); }}>{t("Reset dimensions")}</button>
      </fieldset>
    {/if}
    <div class="cards">
      {#each starters as starter (starter.id)}
        <button data-starter={starter.id} disabled={disabled || invalid} onclick={() => onstart(starter, selection)}>
          <svg viewBox="0 0 24 24" aria-hidden="true" class={starter.icon}>
            {#if starter.icon === "colour"}
              <path d="M12 3c3.6 4.6 5.6 7.8 5.6 10.6a5.6 5.6 0 0 1-11.2 0C6.4 10.8 8.4 7.6 12 3Z" class="fill" />
              <path d="M9.3 14.200a2.8 2.8 0 0 0 2.5 2.7" class="line" />
            {:else}
              <path d="M7.5 10.500h9l-1 9.500h-7z" class="line" />
              <circle cx="9" cy="7.6" r="2.3" class="fill" />
              <circle cx="13" cy="6" r="2.8" class="fill" />
              <circle cx="15.7" cy="8.4" r="1.9" class="fill" />
            {/if}
          </svg>
          <span>{t(starter.title)}</span>
        </button>
      {/each}
    </div>
  {/if}
  <p>
    {t("or drag something in from the shelf")}
    {#if onlessons}<button class="lessons" onclick={onlessons}>{t("pick a lesson")}</button>{/if}
  </p>
</section>

<style>
  .starters {
    position: absolute;
    z-index: 7;
    right: 0.8rem;
    bottom: 2.9rem;
    width: min(13.5rem, calc(100% - 5.5rem));
    box-sizing: border-box;
    max-height: calc(100% - 3.5rem);
    overflow: auto;
    padding: 0.6rem;
    border: 1px solid var(--edge);
    border-radius: 14px;
    color: var(--ink);
    background: color-mix(in srgb, var(--surface) 90%, transparent);
    box-shadow: 0 8px 24px var(--shadow);
  }
  h3 {
    margin: 0 0 0.4rem 0.15rem;
    color: var(--dim);
    font-size: 0.68rem;
    letter-spacing: 0.06em;
    text-transform: uppercase;
  }
  select {
    box-sizing: border-box;
    width: 100%;
    margin-bottom: .4rem;
    min-height: 36px;
    padding: .25rem;
    border-radius: 8px;
    border: 1px solid var(--edge);
    background: var(--surface);
    color: var(--ink);
    font: inherit;
    font-size: .75rem;
  }
  .starters.shaping {
    width: min(21rem, calc(100% - 1.6rem));
    max-height: calc(100% - 3.5rem);
    overscroll-behavior: contain;
  }
  .profiles {
    min-width: 0;
    margin: .2rem 0 .45rem;
    padding: .45rem .55rem;
    border: 1px solid var(--edge);
    border-radius: .65rem;
    font-size: .79rem;
    font-variant-numeric: tabular-nums;
    background: var(--surface);
  }
  .profiles legend { padding: 0 .25rem; font-weight: 650; }
  .previews { display: flex; gap: .4rem; }
  .preview {
    display: flex;
    flex-wrap: wrap;
    justify-content: center;
    align-items: center;
    flex: 1;
    gap: .15rem;
    min-width: 0;
    min-height: 44px;
    color: var(--ink);
    font: inherit;
    border-radius: .5rem;
  }
  button.preview {
    padding: .2rem;
    background: var(--surface);
    border: 1px solid var(--edge);
    cursor: pointer;
  }
  button.preview[aria-pressed="true"] {
    border-color: var(--action);
    box-shadow: inset 0 0 0 1px var(--action);
    background: color-mix(in srgb, var(--action) 10%, var(--surface));
    font-weight: 700;
  }
  .preview svg { width: 2.5rem; height: 3.45rem; color: var(--primary); }
  .guide { margin: .25rem 0 .45rem; text-align: center; color: var(--dim); }
  .profiles label {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto;
    align-items: center;
    gap: 0 .3rem;
    overflow-wrap: anywhere;
  }
  .profiles .outline { display: grid; grid-template-columns: 1fr; }
  .outline textarea { font: .9rem monospace; padding: .3rem; width: 100%; box-sizing: border-box; }
  .profiles .outline-option input, .profiles .size input { grid-column: 2; width: auto; }
  .profiles .size input { width: 5rem; }
  .profiles .size select { min-height: 44px; margin: 0; }
  .profiles input {
    grid-column: 1 / -1;
    accent-color: var(--action);
    width: 100%;
    min-width: 0;
    height: 2rem;
    margin: 0;
    cursor: pointer;
  }
  .reset {
    display: block;
    margin: 0 auto;
    padding: .35rem;
    border: 0;
    background: none;
    color: var(--primary);
    font: inherit;
    text-decoration: underline;
    cursor: pointer;
  }
  @media (pointer: coarse) {
    .profiles input, .reset { min-height: 44px; }
  }
  .cards { display: grid; gap: 0.35rem; }
  .cards button {
    min-height: 44px;
    display: flex;
    align-items: center;
    gap: 0.5rem;
    padding: 0.25rem 0.6rem;
    border: 1px solid var(--edge);
    border-radius: 11px;
    color: var(--ink);
    background: var(--surface);
    cursor: pointer;
    font-size: 0.8rem;
    font-weight: 650;
    text-align: start;
  }
  .cards button:hover:not(:disabled) { border-color: var(--action); }
  .cards button:disabled { opacity: 0.55; cursor: default; }
  svg { width: 24px; height: 24px; flex: none; }
  .fill { fill: color-mix(in srgb, var(--action) 65%, var(--surface)); }
  .foam .fill { fill: color-mix(in srgb, var(--instrument) 55%, var(--surface)); }
  .colour .fill { fill: color-mix(in srgb, var(--discovery) 70%, var(--surface)); }
  .line { fill: none; stroke: var(--ink); stroke-width: 1.4; stroke-linejoin: round; stroke-linecap: round; }
  p { margin: 0.45rem 0.15rem 0; color: var(--dim); font-size: 0.72rem; line-height: 1.4; }
  .lessons {
    display: block;
    min-height: 32px;
    padding: 0.2rem 0;
    border: 0;
    color: var(--primary);
    background: none;
    cursor: pointer;
    font: inherit;
    font-weight: 700;
    text-decoration: underline;
  }
  @media (max-width: 640px) {
    .starters { bottom: 2.4rem; width: min(17rem, calc(100% - 5.2rem)); padding: 0.45rem; }
    .cards { grid-template-columns: 1fr 1fr; }
    .cards button { gap: 0.3rem; padding: 0.2rem 0.4rem; font-size: 0.7rem; line-height: 1.15; }
    svg { width: 20px; height: 20px; }
  }
</style>
