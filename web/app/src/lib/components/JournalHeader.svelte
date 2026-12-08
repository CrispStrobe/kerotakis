<script lang="ts">
  import { tick } from "svelte";
  import { t } from "../i18n.svelte";

  let {
    entryCount, hiddenCommands, collapsed, canCompose, canExport = false,
    showTrace = $bindable(false), composing = $bindable(false),
    oncollapse, onreport, oncopy, onsave, onshare, onprint,
  }: {
    entryCount: number;
    hiddenCommands: number;
    collapsed: boolean;
    canCompose: boolean;
    canExport?: boolean;
    showTrace?: boolean;
    composing?: boolean;
    oncollapse: () => void;
    onreport?: () => void;
    oncopy?: () => Promise<void>;
    onsave?: () => void;
    onshare?: () => void;
    onprint?: () => void;
  } = $props();

  let menu: HTMLDetailsElement;
  let copyMessage = $state("");
  $effect(() => {
    if (!copyMessage) return;
    const timer = setTimeout(() => (copyMessage = ""), 3000);
    return () => clearTimeout(timer);
  });

  function close(focus = false) {
    if (!menu?.open) return;
    menu.open = false;
    if (focus) menu.querySelector("summary")?.focus();
  }

  function showCommands(show: boolean) {
    showTrace = show;
    close(true);
  }

  function toggleComposer() {
    composing = !composing;
    close(true);
    if (composing) void tick().then(() =>
      document.querySelector<HTMLElement>("#journal-note-composer textarea")?.focus(),
    );
  }

  async function copyJournal() {
    close(true);
    copyMessage = "";
    try {
      await oncopy?.();
      copyMessage = t("Journal copied.");
    } catch {
      copyMessage = t("Could not copy the journal.");
    }
  }
</script>

<svelte:window
  onpointerdown={(event) => {
    if (event.target instanceof Node && !menu?.contains(event.target)) close();
  }}
  onkeydowncapture={(event) => {
    if (event.key === "Escape" && menu?.open) {
      event.stopPropagation();
      close(true);
    }
  }}
/>

<div class="pane-heading journal-heading">
  <strong class="pane-title">{t("lab journal")}</strong>
  <span class="entry-count" title={t("notebook entries")}>{entryCount}</span>
  <details class="journal-menu" bind:this={menu}>
    <summary aria-label={t("Journal options")} title={copyMessage || t("Journal options")} onclick={() => (copyMessage = "")}>…</summary>
    <div class="journal-options">
      <div class="journal-view" role="group" aria-label={t("journal view")}>
        <button type="button" aria-pressed={!showTrace} aria-label={t("observations")}
          onclick={() => showCommands(false)}>{t("observations")}</button>
        <button type="button" class="trace-toggle" aria-pressed={showTrace} aria-label={t("full trace")}
          onclick={() => showCommands(true)}>
          {t("full trace")}
          {#if hiddenCommands > 0}<span class="count" aria-hidden="true">{hiddenCommands}</span>{/if}
        </button>
      </div>
      {#if canCompose}
        <button type="button" class="composer-toggle" aria-expanded={composing}
          aria-controls="journal-note-composer" aria-label={t("add note")} onclick={toggleComposer}>{t("add note")}</button>
      {/if}
      {#if onreport}<button type="button" onclick={() => { close(true); onreport?.(); }}>{t("Lab report")}</button>{/if}
      {#if oncopy}<button type="button" disabled={!canExport} onclick={() => void copyJournal()}>{t("Copy Journal")}</button>{/if}
      {#if onsave}<button type="button" disabled={!canExport} onclick={() => { close(true); onsave?.(); }}>{t("Save Journal…")}</button>{/if}
      {#if onshare}<button type="button" disabled={!canExport} onclick={() => { close(true); onshare?.(); }}>{t("Share Notebook…")}</button>{/if}
      {#if onprint}<button type="button" disabled={!canExport} onclick={() => { close(true); onprint?.(); }}>{t("Print Notebook…")}</button>{/if}
    </div>
  </details>
  <span class="copy-status" class:visible={Boolean(copyMessage)} role="status">{copyMessage}</span>
  <button
    class="panel-collapse"
    aria-expanded={!collapsed}
    aria-label={collapsed ? t("open lab journal") : t("collapse lab journal")}
    title={collapsed ? t("open lab journal") : t("collapse lab journal")}
    onclick={oncollapse}
  >{collapsed ? "‹" : "›"}</button>
</div>

<style>
  .pane-heading {
    position: relative;
    min-height: 44px;
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 6px 10px;
    border-bottom: 1px solid var(--edge);
  }
  .pane-title {
    min-width: 0;
    flex: 1;
    overflow: hidden;
    font-size: .86rem;
    line-height: 1.2;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .entry-count, .count {
    padding: 2px 6px;
    border-radius: 999px;
    color: var(--dim);
    background: var(--surface-raised);
    font-size: .65rem;
  }
  summary, .panel-collapse {
    display: grid;
    place-items: center;
    min-width: 36px;
    min-height: 36px;
    padding: 0;
    border: 1px solid var(--edge);
    border-radius: 9px;
    color: var(--ink);
    background: var(--surface-raised);
    font: inherit;
    cursor: pointer;
  }
  summary { list-style: none; font-size: 1.15rem; }
  summary::-webkit-details-marker { display: none; }
  .journal-options {
    position: absolute;
    z-index: 15;
    inset: calc(100% + 3px) 6px auto auto;
    display: grid;
    width: min(16rem, calc(100% - 12px));
    max-height: 55dvh;
    overflow-y: auto;
    padding: 4px;
    border: 1px solid var(--edge);
    border-radius: 10px;
    background: var(--surface);
    box-shadow: 0 6px 20px var(--shadow);
  }
  .journal-view { display: grid; border-bottom: 1px solid var(--edge); }
  .journal-options button {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 4px;
    min-height: 44px;
    padding: 4px 8px;
    border: 0;
    border-radius: 5px;
    color: var(--ink);
    background: transparent;
    font: inherit;
    font-size: .8rem;
    text-align: start;
  }
  .journal-options button:enabled { cursor: pointer; }
  .journal-options button:enabled:hover,
  .journal-options button[aria-pressed="true"] { color: var(--primary); background: var(--surface-raised); }
  .journal-options button:disabled { opacity: .45; }
  .copy-status {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip-path: inset(50%);
    white-space: nowrap;
  }
  .copy-status.visible {
    inset: calc(100% + 3px) 6px auto auto;
    z-index: 15;
    width: auto;
    height: auto;
    max-width: calc(100% - 12px);
    padding: .35rem .6rem;
    border: 1px solid var(--edge);
    border-radius: 6px;
    color: var(--ink);
    background: var(--surface);
    clip-path: none;
    white-space: normal;
    font-size: .75rem;
    pointer-events: none;
  }
  @media (max-width: 980px) {
    .panel-collapse { display: none; }
    summary { min-width: 44px; min-height: 44px; }
  }
</style>
