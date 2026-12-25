<script lang="ts">
  import { untrack, type Snippet } from "svelte";
  import { t } from "../i18n.svelte";
  import type { KeyValueStorage } from "../worldState";

  type Section = "details" | "result" | "report" | "entries";
  const names: Record<Section, string> = {
    details: "selected vessel details",
    result: "latest computed result",
    report: "Lab report",
    entries: "observations",
  };
  const defaults: Record<Section, number> = { details: 18, result: 26, report: 24, entries: 86 };
  const storageKey = "kerotakis.journal-section-sizes.v1";
  const minHeight = 60;

  let {
    details, result, report, entries, resultOpen = true, storage,
    collapsed = $bindable({}),
  }: {
    details?: Snippet;
    result?: Snippet;
    report?: Snippet;
    entries: Snippet;
    resultOpen?: boolean;
    storage: KeyValueStorage | null;
    collapsed?: Partial<Record<Section, boolean>>;
  } = $props();

  function readSizes() {
    try {
      const saved = JSON.parse(storage?.getItem(storageKey) ?? "{}") ?? {};
      return Object.fromEntries(
        Object.entries(defaults).map(([key, fallback]) => [
          key, typeof saved[key] === "number" && saved[key] > 0 && saved[key] <= 1_000
            ? saved[key] : fallback,
        ]),
      ) as Record<Section, number>;
    } catch {
      return { ...defaults };
    }
  }

  let sizes = $state(untrack(readSizes));
  let stack: HTMLDivElement;
  let dragging = $state<{ pointer: number; y: number; pair: Allocation } | null>(null);
  const sections = $derived((Object.entries({ details, result, report, entries }) as [Section, Snippet | undefined][])
    .filter((entry): entry is [Section, Snippet] => entry[1] !== undefined));
  const isCollapsed = (section: Section) => sections.length > 1 && Boolean(collapsed[section]);
  const adjustable = (section: Section) => !isCollapsed(section) && (section !== "result" || resultOpen);
  const id = (section: Section) => `journal-section-${section}`;

  function save() {
    try {
      storage?.setItem(storageKey, JSON.stringify(sizes));
    } catch {
      // The current layout can still be resized with storage blocked.
    }
  }

  type Allocation = { before: Section; after: Section; height: number; combined: number; size: number };
  function allocation(before: Section, after: Section): Allocation | null {
    const upper = stack.querySelector<HTMLElement>(`#${id(before)}`);
    const lower = stack.querySelector<HTMLElement>(`#${id(after)}`);
    if (!upper || !lower) return null;
    const height = upper.getBoundingClientRect().height;
    const combined = height + lower.getBoundingClientRect().height;
    if (combined <= 2 * minHeight) return null;
    return { before, after, height, combined, size: sizes[before] + sizes[after] };
  }

  function resize(pair: Allocation, height: number) {
    const share = Math.max(minHeight, Math.min(pair.combined - minHeight, height)) / pair.combined;
    sizes[pair.before] = pair.size * share;
    sizes[pair.after] = pair.size * (1 - share);
  }

  function beginDrag(event: PointerEvent, before: Section, after: Section) {
    if (event.button !== 0 || dragging) return;
    const pair = allocation(before, after);
    if (!pair) return;
    (event.currentTarget as HTMLElement).setPointerCapture(event.pointerId);
    dragging = { pointer: event.pointerId, y: event.clientY, pair };
  }

  function drag(event: PointerEvent) {
    if (dragging?.pointer !== event.pointerId) return;
    resize(dragging.pair, dragging.pair.height + event.clientY - dragging.y);
  }

  function finishDrag(event: PointerEvent) {
    if (dragging?.pointer !== event.pointerId) return;
    dragging = null;
    save();
  }

  function resizeByKey(event: KeyboardEvent, before: Section, after: Section) {
    if (!["ArrowUp", "ArrowDown", "Home", "End"].includes(event.key)) return;
    const pair = allocation(before, after);
    if (!pair) return;
    event.preventDefault();
    const heights: Record<string, number> = {
      ArrowUp: pair.height - 16, ArrowDown: pair.height + 16,
      Home: minHeight, End: pair.combined - minHeight,
    };
    resize(pair, heights[event.key] ?? pair.height);
    save();
  }
</script>

<div class="journal-sections" class:dragging={dragging !== null} bind:this={stack}>
  {#each sections as [section, content], index (section)}
    {@const folded = isCollapsed(section)}
    {@const next = sections.slice(index + 1).find(([key]) => adjustable(key))?.[0]}
    <div class="journal-region" class:entries={section === "entries"} class:compact={!adjustable(section)}
      id={id(section)} hidden={folded} style:flex-grow={adjustable(section) ? sizes[section] : 0}>
      {@render content()}
    </div>
    {#if sections.length > 1}
      <div class="section-divider" class:folded>
        {#if !folded && adjustable(section) && next}
          <!-- ARIA splitters are focusable separators with keyboard movement. -->
          <!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
          <div class="section-grip" role="separator" aria-orientation="horizontal"
            aria-label={t("resize {section}", { section: t(names[section]) })} aria-controls={id(section)}
            aria-valuenow={Math.round(100 * sizes[section] / (sizes[section] + sizes[next]))}
            tabindex="0"
            onpointerdown={(event) => beginDrag(event, section, next)}
            onpointermove={drag} onpointerup={finishDrag} onpointercancel={finishDrag}
            onlostpointercapture={finishDrag}
            onkeydown={(event) => resizeByKey(event, section, next)}>
            <span aria-hidden="true"></span>
          </div>
        {/if}
        <button type="button" class="section-toggle" aria-expanded={!folded} aria-controls={id(section)}
          aria-label={t(folded ? "expand {section}" : "collapse {section}", { section: t(names[section]) })}
          title={t(folded ? "expand {section}" : "collapse {section}", { section: t(names[section]) })}
          onclick={() => (collapsed[section] = !folded)}>
          {#if folded}<span>{t(names[section])}</span>{/if}
          <span aria-hidden="true">{folded ? "⌄" : "⌃"}</span>
        </button>
      </div>
    {/if}
  {/each}
</div>

<style>
  .journal-sections { flex: 1; min-height: 0; display: flex; flex-direction: column; overflow-y: auto; }
  .journal-region {
    flex-basis: 0;
    min-height: 60px;
    min-width: 0;
    display: flex;
    flex-direction: column;
    overflow: auto;
  }
  .journal-region[hidden] { display: none; }
  .journal-region.compact { flex: none; min-height: 0; }
  #journal-section-result:not(.compact) { min-height: 82px; }
  .journal-region > :global(.inspector),
  .journal-region > :global(.feed) { flex: 1; min-height: 0; max-height: none; }
  .journal-region > :global(.result-card) { max-height: none; margin-block: 3px; }
  .journal-region > :global(.result-card[open]) { flex-grow: 1; }
  .journal-region :global(.result-body) { max-height: none; }
  .section-divider {
    display: flex;
    justify-content: flex-end;
    flex: none;
    min-height: 22px;
    border-block: 1px solid var(--edge);
    background: var(--surface-raised);
  }
  .section-grip { flex: 1; display: grid; place-items: center; cursor: row-resize; touch-action: none; }
  .section-grip span { width: 26px; height: 6px; border-block: 1px solid var(--dim); }
  .section-grip:hover, .section-grip:focus-visible { background: color-mix(in srgb, var(--primary) 10%, var(--surface-raised)); }
  .section-toggle { min-width: 34px; min-height: 22px; border: 0; padding: 0 .45rem; color: var(--ink); background: transparent; font: inherit; cursor: pointer; }
  /* Chrome, in px: the arrow comes from a fallback font whose own line box
     made each divider 95 px tall at 200% text. */
  .section-toggle [aria-hidden] { display: block; height: 16px; overflow: hidden; font-size: 16px; line-height: 16px; }
  .section-toggle:hover, .section-toggle:focus-visible { color: var(--primary); }
  .folded .section-toggle { width: 100%; min-height: 30px; display: flex; align-items: center; justify-content: space-between; font-size: .73rem; }
  .dragging { cursor: row-resize; user-select: none; }
  @media print {
    .journal-sections, .journal-region.entries { display: block !important; overflow: visible !important; }
    .section-divider, .journal-region:not(.entries) { display: none !important; }
  }
</style>
