<script lang="ts">
  import { atomModel, ionConfigurations, ionSubshellChanges } from "../atomModel";
  import type { ElementContentRoute, ElementInfo } from "../elements";
  import { t } from "../i18n.svelte";
  import OrbitalViewer from "./OrbitalViewer.svelte";

  let { element, lesson, onlesson }: {
    element: ElementInfo;
    lesson?: ElementContentRoute;
    onlesson?: (file: string) => void;
  } = $props();

  const MODES = [
    { id: "shells", label: "Bohr model" },
    { id: "subshells", label: "Subshell configuration" },
    { id: "valence", label: "Valence electrons" },
    { id: "ions", label: "Atom and ion" },
    { id: "orbitals", label: "Orbital shapes" },
  ] as const;

  let mode = $state<(typeof MODES)[number]["id"]>("shells");
  let animated = $state(false);
  let selection = $state<string | null>(null);
  let charge = $state(0);
  const ions = $derived(ionConfigurations(element));
  const model = $derived(atomModel(element, mode === "ions" ? charge : 0));
  const ionChanges = $derived(ionSubshellChanges(element, charge));
  const selectedSubshell = $derived(model.subshells.find(({ name }) => name === selection));
  const highlightedSubshells = $derived.by(() => {
    switch (mode) {
      case "ions": return new Set(ionChanges.map(({ name }) => name));
      case "valence": return new Set(model.subshells.filter((s) =>
        s.n === element.period || model.inner.includes(s)).map((s) => s.name));
      case "subshells": return new Set([selectedSubshell?.name]);
      default: return new Set(model.subshells.filter((s) => s.n === Number(selection)).map((s) => s.name));
    }
  });
  const diagramShells = $derived(model.shells.map((shell) => ({
    ...shell,
    highlights: model.subshells.filter((s) => s.n === shell.n)
      .flatMap((s) => Array<boolean>(s.electrons).fill(highlightedSubshells.has(s.name))),
  })));

  function select(value: string) {
    selection = selection === value ? null : value;
  }
</script>

<section class="atom" aria-label={t("Atomic model for {element}", { element: t(element.name) })}>
  <div class="atom-controls">
    <div class="modes" role="group" aria-label={t("Atomic model view")}>
      {#each MODES as view (view.id)}
        <button type="button" aria-pressed={mode === view.id} onclick={() => { mode = view.id; selection = null; }}>
          {t(view.label)}
        </button>
      {/each}
    </div>
    {#if mode !== "orbitals"}
      <button class="motion" type="button" onclick={() => (animated = !animated)}>
        {t(animated ? "Pause animation" : "Play animation")}
      </button>
    {/if}
  </div>

  {#if mode === "orbitals"}
    <OrbitalViewer />
  {:else}
    <div class="atom-body">
      <div class="diagram" aria-hidden="true">
        <span class="nucleus">{model.symbol}</span>
        {#each diagramShells as shell (shell.n)}
          <div
            class="orbit"
            class:highlight={shell.highlights.includes(true)}
            style:--diameter={`${19 + shell.n * 10.6}%`}
            style:--duration={`${7 + shell.n * 2}s`}
          >
            <div class="orbit-points" class:animated>
              {#each shell.highlights as highlighted, i (i)}
                {@const angle = 2 * Math.PI * i / shell.electrons + shell.n * 0.37}
                <span class="electron"
                  class:highlighted
                  style:left={`${50 + 50 * Math.cos(angle)}%`}
                  style:top={`${50 + 50 * Math.sin(angle)}%`}
                ></span>
              {/each}
            </div>
          </div>
        {/each}
      </div>

      <div class="readout">
        {#if mode === "shells"}
          <p>{t("Neutral atom: {count} electrons", { count: element.z })}</p>
          <div class="chips" role="group" aria-label={t("Electron shells")}>
            {#each model.shells as shell (shell.n)}
              <button type="button" aria-pressed={selection === String(shell.n)} onclick={() => select(String(shell.n))}>
                <span>n = {shell.n}</span>
                <strong>{shell.electrons} e⁻</strong>
              </button>
            {/each}
          </div>
          <p class="note">{t("The Bohr model shows shell populations schematically.")}</p>
        {:else if mode === "subshells"}
          <p>{t("Ground-state electron configuration")}</p>
          <div class="chips" role="group" aria-label={t("Occupied subshells")}>
            {#each model.subshells as subshell (subshell.name)}
              <button type="button" aria-pressed={selection === subshell.name}
                aria-label={t("{name}: {count} electrons", { name: subshell.name, count: subshell.electrons })}
                onclick={() => select(subshell.name)}>
                {subshell.name}<sup>{subshell.electrons}</sup>
              </button>
            {/each}
          </div>
          {#if selectedSubshell}
            <div class="orbital-row">
              <span>{t("{name}: {count} electrons", { name: selectedSubshell.name, count: selectedSubshell.electrons })}</span>
              <div class="orbital-boxes" aria-hidden="true">
                {#each selectedSubshell.boxes as box, i (i)}
                  <span>{box}</span>
                {/each}
              </div>
            </div>
          {/if}
        {:else if mode === "ions"}
          {#if ions.length}
            <div class="chips" role="group" aria-label={t("Charge state")}>
              <button type="button" aria-pressed={charge === 0} onclick={() => (charge = 0)}>{element.symbol}</button>
              {#each ions as ion (ion.charge)}
                <button type="button" aria-pressed={charge === ion.charge} onclick={() => (charge = ion.charge)}>
                  {ion.label}
                </button>
              {/each}
            </div>
            <p aria-live="polite">
              {t("{protons} protons · {electrons} electrons", { protons: element.z, electrons: model.electrons })}
            </p>
            {#each ionChanges as change (change.name)}
              <p>{t("{name}: {before} → {after} electrons", change)}</p>
            {/each}
            {#if lesson && onlesson}
              <button type="button" onclick={() => onlesson?.(lesson!.key)}>
                {t("Related lab lesson: {title}", { title: t(lesson.title) })}
              </button>
            {/if}
          {:else}
            <p>{t("Try lithium, fluorine, sodium, magnesium, chlorine, potassium, calcium or iron for an ion comparison.")}</p>
          {/if}
        {:else}
          {#if model.transition}
            <p>{t("Period shell n = {n}: {count} electrons", { n: element.period, count: model.outer })}</p>
            {#if model.inner.length}
              <p>{t("Nearby d and f subshells")}</p>
              <div class="chips">
                {#each model.inner as subshell (subshell.name)}
                  <span class="occupancy">{subshell.name}<sup>{subshell.electrons}</sup></span>
                {/each}
              </div>
            {/if}
            <p class="note">{t("For these metals, which electrons participate in bonding depends on the compound.")}</p>
          {:else}
            <p>{t("Valence electrons in the outer shell: {count}", { count: model.outer })}</p>
          {/if}
        {/if}
        {#if model.predicted}
          <p class="note">{t("Theoretical electron configuration")}</p>
        {/if}
      </div>
    </div>
  {/if}
</section>

<style>
  .atom {
    margin: 0.65rem 0;
    border: 1px solid var(--edge);
    border-radius: 0.65rem;
    padding: 0.65rem;
    background: var(--panel);
  }
  .atom-controls, .modes, .chips, .orbital-boxes {
    display: flex;
    flex-wrap: wrap;
    gap: 0.3rem;
  }
  .atom-controls { justify-content: space-between; gap: 0.5rem; }
  button, .occupancy {
    background: var(--panel-raised);
    color: var(--ink);
    border: 1px solid var(--edge);
    border-radius: 0.4rem;
    min-height: 36px;
    padding: 0.25rem 0.55rem;
    font: inherit;
    font-size: 0.8rem;
  }
  button { cursor: pointer; }
  button[aria-pressed="true"] { border-color: var(--hot); box-shadow: inset 0 -2px var(--hot); }
  button:focus-visible { outline: 2px solid var(--hot); outline-offset: 2px; }
  .atom-body {
    display: grid;
    grid-template-columns: minmax(9rem, 15rem) minmax(0, 1fr);
    gap: 0.8rem;
    align-items: center;
  }
  .diagram { position: relative; aspect-ratio: 1; width: 100%; max-width: 15rem; justify-self: center; }
  .orbit, .nucleus {
    position: absolute;
    top: 50%;
    left: 50%;
    transform: translate(-50%, -50%);
    border-radius: 50%;
  }
  .nucleus {
    display: grid;
    place-items: center;
    width: 17%;
    aspect-ratio: 1;
    background: var(--panel-raised);
    border: 1px solid var(--edge-strong);
    font-weight: 700;
    font-size: 0.8rem;
  }
  .orbit {
    width: var(--diameter);
    aspect-ratio: 1;
    border: 1px solid var(--edge-strong);
    color: var(--dim);
    pointer-events: none;
  }
  .orbit.highlight { border-color: var(--hot); }
  .orbit-points {
    position: absolute;
    inset: 0;
    animation: orbit var(--duration) linear infinite paused;
  }
  .orbit-points.animated { animation-play-state: running; }
  @keyframes orbit { to { transform: rotate(1turn); } }
  .electron {
    position: absolute;
    width: 0.27rem;
    height: 0.27rem;
    transform: translate(-50%, -50%);
    border-radius: 50%;
    background: currentColor;
  }
  .electron.highlighted { background: var(--hot); }
  .readout { font-size: 0.85rem; }
  .readout p { margin: 0.45rem 0; }
  .chips button strong { display: block; font-size: 0.72rem; }
  .note { color: var(--dim); font-size: 0.75rem; }
  .occupancy { min-height: auto; }
  .orbital-row { margin-top: 0.65rem; }
  .orbital-boxes { margin-top: 0.25rem; }
  .orbital-boxes span {
    display: grid;
    place-items: center;
    width: 1.65rem;
    height: 1.65rem;
    border: 1px solid var(--edge-strong);
    border-radius: 0.2rem;
    font-family: monospace;
  }
  @media (max-width: 560px) {
    .atom-body { grid-template-columns: 1fr; gap: 0; }
  }
  @media (prefers-reduced-motion: reduce) {
    .orbit-points { animation: none; }
    .motion { display: none; }
  }
</style>
