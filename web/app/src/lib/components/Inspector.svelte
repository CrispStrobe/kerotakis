<script lang="ts">
  import type { ParticleCensus } from "../host/EngineHost";
  import ParticleView from "./ParticleView.svelte";
  import InstrumentTray from "./InstrumentTray.svelte";
  import { t } from "../i18n.svelte";
  import { gasTestLabel } from "../gasTests";
  import { spectatorPhrase } from "../ionic";
  import type { Precipitation } from "../reactionMicroscope";
  import { engineText } from "../engineText";

  let {
    vessel,
    lines,
    particles = undefined,
    boundary = "open",
    busy = false,
    microscope,
    microscopeName,
    reaction,
    position = 0,
    total = 0,
    onjump,
    onparticles,
    onclose,
    onaction,
  }: {
    vessel: number;
    lines: string[];
    particles?: ParticleCensus;
    boundary?: string;
    busy?: boolean;
    microscope?: string;
    microscopeName?: string;
    reaction?: (Precipitation & { position: number }) | null;
    position?: number;
    total?: number;
    onjump?: (position: number) => void;
    onparticles: () => void;
    onclose: () => void;
    onaction?: (line: string) => void;
  } = $props();

  const v = $derived(`v${vessel + 1}`);
  // The four classical gas tests (EXP-31): applied to the headspace, and
  // each button is exactly the grammar line — `test v1 pop`.
  /**
   * The four gas tests, as wire tokens and as the English a reader sees.
   *
   * The tokens used to go straight to `t()`, which made `limewater` the
   * dictionary key for BOTH the substance and the test for it — and the
   * merge in `i18n.svelte` lets `messages` win, so the shelf called a
   * bottle of limewater "Kalkwasserprobe", the test. You do not pour a
   * test into a beaker.
   *
   * One English string, one meaning: the test's key now says it is a
   * test. This is GUI-124's rule applied to a second wire token — a
   * compound identifier is not a sentence, and handing one to the
   * dictionary is how two unrelated things end up sharing a key.
   */
  const GAS_TESTS = ["pop", "splint", "limewater", "litmus"] as const;
</script>

<section class="inspector" aria-label={t("vessel v{vessel} detail", { vessel: vessel + 1 })}>
  <header>
    <span class="detail-heading">
      <small>{t("selected vessel details")}</small>
      <h2>v{vessel + 1}</h2>
    </span>
    <button disabled={busy} onclick={onparticles}>{t("particles")}</button>
    <button onclick={onclose} aria-label={t("close inspector")}>×</button>
  </header>
  {#if microscope && !busy}
    <section class="detail-section" aria-label={t("Reaction microscope")}>
      <h3>{t("Reaction microscope")} · {t(microscopeName ?? microscope.replaceAll("_", " "))}</h3>
      <div class="microscope-timeline">
        <button aria-label={t("Previous timeline step")} disabled={position === 0} onclick={() => onjump?.(position - 1)}>←</button>
        <span aria-live="polite">{t("Timeline step {step}", { step: position })}</span>
        <button aria-label={t("Next timeline step")} disabled={position >= total} onclick={() => onjump?.(position + 1)}>→</button>
      </div>
      {#if reaction?.position === position}
        {#if reaction.ionic}
          {@const spectators = spectatorPhrase(reaction.ionic)}
          <strong>{t("Net ionic equation")}</strong>
          <p class="reaction-equation">{reaction.ionic.equation}</p>
          {#if spectators}<p>{t("Ions remaining in solution include {ions}.", { ions: spectators })}</p>{/if}
        {:else}
          <p>{t("The engine recorded precipitation here. No net ionic equation is available.")}</p>
        {/if}
      {:else if reaction}
        <button onclick={() => onjump?.(reaction.position)}>
          {t("Go to precipitation at step {step}", { step: reaction.position })}
        </button>
      {:else}
        <p>{t("No precipitation was recorded for this solid in the steps shown.")}</p>
      {/if}
    </section>
  {/if}
  {#if particles && !busy}
    <svelte:boundary>
      <ParticleView census={particles} />
      {#snippet failed(error)}
        <p class="fail">{t("the particle view could not be drawn: {error}", { error: String(error) })}</p>
      {/snippet}
    </svelte:boundary>
  {/if}
  {#if onaction}
    <section class="detail-section" aria-label={t("measure selected vessel") }>
      <h3>{t("measure")}</h3>
      <InstrumentTray {vessel} {busy} onmeasure={onaction} />
    </section>
    <details class="detail-section gas-section">
      <summary aria-label={t("gas tests on {vessel}", { vessel: v })}>{t("gas tests")}</summary>
      <p>{t("Apply a test to the headspace of the selected vessel.")}</p>
      <div class="actions" role="group">
        {#each GAS_TESTS as test (test)}
          <button disabled={busy} onclick={() => onaction(`test ${v} ${test}`)}>{t(gasTestLabel(test))}</button>
        {/each}
      </div>
    </details>
  {/if}
  <section class="computed-state" aria-label={t("computed state") }>
    <h3>{t("computed state")}</h3>
    <pre>{lines.map(engineText).join("\n")}</pre>
  </section>
</section>

<style>
  .microscope-timeline { display: flex; align-items: center; gap: 0.6rem; margin-block: 0.3rem; }
  .reaction-equation { font-size: 1rem; }
  .inspector {
    border-bottom: 1px solid var(--edge);
    display: flex;
    flex-direction: column;
    /* The instrument and action rows can be taller than their share of a
       narrow journal. Keep them in their own scroll region so they never
       paint over (or steal pointer events from) the notebook below. */
    flex: 0 1 55%;
    min-height: 0;
    max-height: 55%;
    overflow-x: hidden;
    overflow-y: auto;
    overscroll-behavior: contain;
  }
  header {
    position: sticky;
    top: 0;
    z-index: 1;
    display: flex;
    align-items: center;
    gap: 0.5rem;
    padding: 0.5rem 1rem;
    border-bottom: 1px solid var(--edge);
    background: var(--panel);
  }
  h2 {
    font-size: 0.85rem;
    margin: 0;
    margin-right: auto;
  }
  .detail-heading { min-width: 0; display: flex; flex: 1; flex-direction: column; }
  .detail-heading small { color: var(--dim); font-size: .52rem; font-weight: 750; letter-spacing: .07em; text-transform: uppercase; }
  .detail-section { padding-top: .55rem; border-bottom: 1px solid color-mix(in srgb, var(--edge) 65%, transparent); }
  h3 { margin: 0; padding: 0 1rem .25rem; color: var(--dim); font-size: .58rem; font-weight: 800; letter-spacing: .08em; text-transform: uppercase; }
  .gas-section { padding-bottom: .55rem; }
  /* The summary carries the h3's weight, since it replaced one. 44px so
     it is a real target on a tablet. */
  .gas-section > summary {
    min-height: 2.75rem;
    display: flex;
    align-items: center;
    padding: 0 1rem;
    font-size: 0.72rem;
    font-weight: 750;
    text-transform: uppercase;
    letter-spacing: 0.04em;
    color: var(--dim);
    cursor: pointer;
  }
  .gas-section p { margin: 0; padding: 0 1rem .25rem; color: var(--dim); font-size: .66rem; line-height: 1.35; }
  button {
    background: var(--panel-raised);
    border: 1px solid var(--edge);
    border-radius: 6px;
    color: var(--ink);
    font: inherit;
    font-size: 0.78rem;
    padding: 0.25rem 0.6rem;
    cursor: pointer;
    min-height: 32px;
  }
  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: 0.35rem;
    padding: 0.2rem 1rem 0;
  }
  .actions button {
    background: var(--panel-raised);
    border: 1px solid var(--edge);
    border-radius: 999px;
    color: var(--ink);
    font: inherit;
    font-size: 0.76rem;
    padding: 0.25rem 0.65rem;
    cursor: pointer;
    min-height: 34px;
  }
  .actions button:hover {
    border-color: var(--hot);
  }
  .fail {
    margin: 0;
    padding: 0.5rem 1rem;
    color: var(--bad);
    font-size: 0.8rem;
  }
  .computed-state { padding-top: .65rem; }
  pre {
    margin: 0;
    padding: 0.35rem 1rem 0.8rem;
    overflow: auto;
    font-size: 0.8rem;
    line-height: 1.5;
    white-space: pre-wrap;
    word-break: break-word;
  }
</style>
