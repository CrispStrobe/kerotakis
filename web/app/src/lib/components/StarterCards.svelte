<script lang="ts">
  /** The empty bench's way in (GUI-140): one tap runs a whole small
   * experiment on the real engine, bottle by bottle. */
  import { t } from "../i18n.svelte";
  import { STARTER_GLASSES, type Starter, type StarterGlass } from "../starters";
  import { KINDS, VESSEL_NAMES } from "../glassware";

  let choice = $state<StarterGlass>("beaker");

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

<section class="starters" aria-label={t("Try one")}>
  {#if starters.length}
    <h3>{t("Try one")}</h3>
    <select aria-label={t("Vessel")} bind:value={choice} {disabled}>
      {#each STARTER_GLASSES as kind (kind)}
        <option value={kind}>{t(VESSEL_NAMES[kind])} · Ø {Math.round(KINDS[kind]!.mouthMm)} mm</option>
      {/each}
      <option value="pair">{t("Compare both flasks")}</option>
    </select>
    <div class="cards">
      {#each starters as starter (starter.id)}
        <button data-starter={starter.id} {disabled} onclick={() => onstart(starter, choice)}>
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
