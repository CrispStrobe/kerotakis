<script lang="ts">
  /**
   * "What next?" (GUI-140): the engine adds ordinary substances to a copy
   * of the vessel and offers the ones that visibly do something. It says
   * which, not what, so there is still something to predict.
   */
  import { t } from "../i18n.svelte";
  import { findIdeas } from "../nextIdeas";
  import type { Suggestion, SuggestReply } from "../host/EngineHost";

  let {
    vessel,
    revision,
    busy = false,
    shelf,
    ask,
    onpick,
  }: {
    vessel: number;
    /** Changes whenever the bench does; stale ideas are withdrawn. */
    revision: string;
    busy?: boolean;
    shelf: readonly { key: string; name: string }[];
    ask: (vessel: number, index: number) => Promise<SuggestReply>;
    onpick: (idea: Suggestion) => void;
  } = $props();

  let open = $state(false);
  let ideas = $state<Suggestion[]>([]);
  let searching = $state(false);
  let run = 0;

  const names = $derived(new Map(shelf.map((item) => [item.key, item.name])));

  async function search() {
    const mine = ++run;
    ideas = [];
    searching = true;
    try {
      await findIdeas(
        (index) => ask(vessel, index),
        (key) => names.has(key),
        (found) => { if (mine === run) ideas = found; },
        () => mine !== run,
      );
    } catch {
      // No answer is no idea; the bench itself is untouched.
    } finally {
      if (mine === run) searching = false;
    }
  }

  // Ideas belong to the state they were tried on.
  let tried = "";
  $effect(() => {
    const now = `${vessel}:${revision}`;
    if (!open) { run += 1; tried = ""; return; }
    if (busy) { run += 1; return; }
    if (now === tried) return;
    tried = now;
    void search();
  });
</script>

<div class="next-ideas" class:open>
  {#if open}
    <section aria-label={t("What next?")} aria-busy={searching}>
      <header>
        <strong>{t("What next?")}</strong>
        <button class="close" aria-label={t("close")} onclick={() => (open = false)}>×</button>
      </header>
      {#if ideas.length}
        <p>{t("Tried on a copy of this vessel. Each does something you can see. What will it be?")}</p>
      {:else}
        <p role="status">{searching || busy
          ? t("trying things out…")
          : t("Nothing ordinary does anything visible here.")}</p>
      {/if}
      <div class="ideas">
        {#each ideas as idea (idea.key)}
          <button data-idea={idea.key} disabled={busy} onclick={() => onpick(idea)}>
            <span>{t(names.get(idea.key) ?? idea.key)}</span>
            {#if idea.slow}<small>{t("needs a minute")}</small>{/if}
          </button>
        {/each}
      </div>
    </section>
  {:else}
    <button class="ask" aria-label={t("What next?")} title={t("What next?")} onclick={() => (open = true)}>
      <svg viewBox="0 0 24 24" aria-hidden="true">
        <path d="M9 17.500h6M10 20.500h4M12 3.500a6 6 0 0 0-3.6 10.800c.6.5.9 1 .9 1.700h5.400c0-.7.3-1.2.9-1.700A6 6 0 0 0 12 3.500Z" />
      </svg>
      <span>{t("What next?")}</span>
    </button>
  {/if}
</div>

<style>
  .next-ideas {
    position: absolute;
    z-index: 7;
    right: 0.8rem;
    bottom: 0.9rem;
    color: var(--ink);
  }
  .next-ideas.open { width: min(13.5rem, calc(100% - 5.5rem)); }
  .ask, section {
    border: 1px solid var(--edge);
    background: color-mix(in srgb, var(--surface) 92%, transparent);
    box-shadow: 0 6px 18px var(--shadow);
  }
  .ask {
    min-height: 44px;
    display: flex;
    align-items: center;
    gap: 0.35rem;
    padding: 0.3rem 0.8rem 0.3rem 0.6rem;
    border-radius: 999px;
    color: var(--ink);
    cursor: pointer;
    font-size: 0.78rem;
    font-weight: 700;
  }
  .ask:hover { border-color: var(--action); }
  svg { width: 20px; height: 20px; fill: none; stroke: var(--action); stroke-width: 1.7; stroke-linecap: round; stroke-linejoin: round; }
  section { box-sizing: border-box; padding: 0.35rem 0.6rem 0.6rem; border-radius: 14px; }
  header { display: flex; align-items: center; justify-content: space-between; font-size: 0.82rem; }
  .close {
    width: 44px;
    height: 36px;
    margin-inline-end: -0.5rem;
    border: 0;
    color: var(--dim);
    background: none;
    cursor: pointer;
    font-size: 1.1rem;
  }
  p { margin: 0 0 0.45rem; color: var(--dim); font-size: 0.7rem; line-height: 1.35; }
  .ideas { display: grid; gap: 0.3rem; }
  .ideas button {
    min-height: 44px;
    display: flex;
    flex-direction: column;
    justify-content: center;
    padding: 0.2rem 0.6rem;
    border: 1px solid var(--edge);
    border-radius: 11px;
    color: var(--ink);
    background: var(--surface);
    cursor: pointer;
    font-size: 0.78rem;
    font-weight: 650;
    text-align: start;
  }
  .ideas button:hover:not(:disabled) { border-color: var(--action); }
  .ideas button:disabled { opacity: 0.55; cursor: default; }
  small { color: var(--dim); font-size: 0.66rem; font-weight: 500; }
  @media (max-width: 640px) {
    /* Low enough that the vessel the ideas are about stays in view. */
    .next-ideas { bottom: 0.4rem; right: 0.5rem; }
    .next-ideas.open { width: min(18.5rem, calc(100% - 5.2rem)); }
    section { padding: 0 0.45rem 0.45rem; }
    p { margin-bottom: 0.3rem; line-height: 1.2; }
    .ideas { grid-template-columns: 1fr 1fr; }
    .ideas button { padding: 0.15rem 0.4rem; font-size: 0.7rem; line-height: 1.15; }
  }
</style>
