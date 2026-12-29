<script lang="ts">
  import type { ParticleCensus } from "../host/EngineHost";
  import type { Frame } from "../thermalHistory";
  import ReferenceModels from "./ReferenceModels.svelte";
  import ThermalHistory from "./ThermalHistory.svelte";
  import ParticleView from "./ParticleView.svelte";
  import InstrumentTray from "./InstrumentTray.svelte";
  import ToolIcon from "./ToolIcon.svelte";
  import { t } from "../i18n.svelte";
  import { gasTestLabel } from "../gasTests";
  import { spectatorPhrase } from "../ionic";
  import type { Precipitation } from "../reactionMicroscope";
  import { engineText } from "../engineText";

  let modelsOpen = $state(false);
  let {
    vessel,
    lines,
    particles = undefined,
    particleLines = undefined,
    boundary = "open",
    busy = false,
    microscope,
    microscopeName,
    reaction,
    position = 0,
    total = 0,
    wall,
    thermalHistory = [],
    onsample,
    onjump,
    onparticles,
    onclose,
    onaction,
  }: {
    vessel: number;
    lines: string[];
    particles?: ParticleCensus;
    particleLines?: string[];
    boundary?: string;
    busy?: boolean;
    microscope?: string;
    microscopeName?: string;
    reaction?: (Precipitation & { position: number }) | null;
    position?: number;
    total?: number;
    wall?: import("../host/EngineHost").SceneVessel;
    thermalHistory?: Frame[];
    onsample?: import("../thermalHistory").SamplingRun;
    onjump?: (position: number) => void;
    onparticles: () => void;
    onclose: () => void;
    onaction?: (line: string) => void;
  } = $props();

  const v = $derived(`v${vessel + 1}`);
  let particlesOpen = $state(false);
  // The four classical gas tests (EXP-31): applied to the headspace, and
  // each button is exactly the grammar line — `test v1 pop`.
  /**
   * The gas tests, as wire tokens and as the English a reader sees.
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
  const GAS_TESTS = ["pop", "splint", "limewater", "litmus", "blue_litmus"] as const;
</script>

<section class="inspector" aria-label={t("vessel v{vessel} detail", { vessel: vessel + 1 })}>
  <header>
    <h2>{v}</h2>
    <button onclick={onclose} aria-label={t("close inspector")} title={t("close inspector")}>×</button>
  </header>
  {#if microscope}
    <section class="detail-section" aria-label={t("Reaction microscope")}>
      <div class="microscope-title">
        <span title={t("Reaction microscope")}><ToolIcon name="microscope" /></span>
        <h3>{t(microscopeName ?? microscope.replaceAll("_", " "))}</h3>
      </div>
      <div class="microscope-timeline">
        <button aria-label={t("Previous timeline step")} title={t("Previous timeline step")} disabled={busy || position === 0} onclick={() => onjump?.(position - 1)}>←</button>
        <span class="step-index" aria-live="polite" aria-label={t("Timeline step {step}", { step: position })}>{position}/{total}</span>
        <button aria-label={t("Next timeline step")} title={t("Next timeline step")} disabled={busy || position >= total} onclick={() => onjump?.(position + 1)}>→</button>
        {#if reaction && reaction.position !== position}
          {@const label = t("Go to precipitation at step {step}", { step: reaction.position })}
          <button class="event-step" aria-label={label} title={label} disabled={busy} onclick={() => onjump?.(reaction.position)}>↓ {reaction.position}</button>
        {/if}
      </div>
      {#if reaction?.position === position}
        {#if reaction.ionic}
          {@const spectators = spectatorPhrase(reaction.ionic)}
          <p class="reaction-equation" aria-label={t("Net ionic equation")}>{reaction.ionic.equation}</p>
          {#if spectators}<p>{t("Ions remaining in solution include {ions}.", { ions: spectators })}</p>{/if}
        {:else}
          <p>{t("The engine recorded precipitation here. No net ionic equation is available.")}</p>
        {/if}
      {:else if !reaction}
        <p>{t("No precipitation was recorded for this solid in the steps shown.")}</p>
      {/if}
    </section>
  {/if}
  {#if onaction}
    <section class="measure-row" aria-label={t("measure selected vessel")}>
      <h3>{t("measure")}</h3>
      <InstrumentTray {vessel} {busy} onmeasure={onaction} />
    </section>
  {/if}
  {#key vessel}
    {#if onaction && wall && (wall.can_calibrate_wall || wall.calibrated_wall_j_per_k != null)}
      <details class="inspector-disclosure">
        <summary>{t("Wall heat capacity")}{wall.calibrated_wall_j_per_k != null ? " · " + wall.calibrated_wall_j_per_k + " J/K" : ""}</summary>
        {#if wall.can_calibrate_wall}
          <form class="actions wall" onsubmit={(e) => {
            e.preventDefault();
            const input = e.currentTarget.querySelector("input");
            if (input?.validity.valid && Number.isFinite(input.valueAsNumber)) onaction?.(`wall ${v} ${input.valueAsNumber}J/K`);
          }}>
            <button type="button" disabled={busy || position !== total} onclick={() => onaction?.(`wall ${v} auto`)}>{t("Estimate from vessel")}</button>
            <label>{t("Measured capacity")} <input type="number" step="any" min="0" required disabled={busy || position !== total} /> J/K</label>
            <button disabled={busy || position !== total}>{t("Set capacity")}</button>
          </form>
        {:else}
          <p>{t("Set capacity before filling the vessel.")}</p>
        {/if}
      </details>
    {/if}
    <ThermalHistory history={thermalHistory} {vessel} {position} {onjump} {busy} {onsample} atEnd={position === total} />
  {/key}
  <details class="inspector-disclosure" bind:open={modelsOpen}>
    <summary>{t("Calibration curves")}</summary>
    {#if modelsOpen}<ReferenceModels temperatureK={wall?.temperature_k} label={wall?.label} liquidMl={(wall?.liquid?.volume_l ?? 0)*1000} />{/if}
  </details>
  <details class="inspector-disclosure" bind:open={particlesOpen}
    ontoggle={(event) => { if (event.currentTarget.open && !particles && !particleLines && !busy) onparticles(); }}>
    <summary>{t("particles")}</summary>
    {#if particlesOpen && particles}
      <svelte:boundary>
        <ParticleView census={particles} />
        {#snippet failed(error)}
          <p class="fail">{t("the particle view could not be drawn: {error}", { error: String(error) })}</p>
        {/snippet}
      </svelte:boundary>
    {:else if particlesOpen && particleLines}
      <pre>{particleLines.map(engineText).join("\n")}</pre>
    {/if}
  </details>
  {#if onaction}
    <details class="inspector-disclosure">
      <summary aria-label={t("gas tests on {vessel}", { vessel: v })}>{t("gas tests")}</summary>
      <div class="actions" role="group">
        {#each GAS_TESTS as test (test)}
          <button disabled={busy} onclick={() => onaction(`test ${v} ${test}`)}>{t(gasTestLabel(test))}</button>
        {/each}
      </div>
    </details>
  {/if}
  <details class="inspector-disclosure">
    <summary>{t("computed state")}</summary>
    <pre>{lines.map(engineText).join("\n")}</pre>
  </details>
</section>

<style>
  .inspector {
    display: flex;
    flex-direction: column;
    min-height: 0;
    overflow: auto;
    overscroll-behavior: contain;
  }
  .inspector > * { flex: 0 0 auto; }
  header {
    position: sticky;
    top: 0;
    z-index: 1;
    display: flex;
    justify-content: space-between;
    align-items: center;
    padding: .25rem .55rem;
    border-bottom: 1px solid var(--edge);
    background: var(--panel);
  }
  h2 { margin: 0; font-size: .9rem; }
  h3 { margin: 0; font-size: .72rem; }
  .detail-section { padding: .35rem .55rem; border-bottom: 1px solid var(--edge); }
  .microscope-title { display: flex; gap: .3rem; align-items: center; min-width: 0; }
  .microscope-title h3 { min-width: 0; overflow-wrap: anywhere; }
  .microscope-timeline { display: flex; flex-wrap: wrap; align-items: center; gap: .3rem; margin-block: .3rem; }
  .step-index { font-size: .78rem; font-variant-numeric: tabular-nums; }
  .event-step { margin-inline-start: auto; }
  p { margin: .25rem 0; color: var(--dim); font-size: .72rem; overflow-wrap: anywhere; }
  .reaction-equation { font-size: .88rem; color: var(--ink); }
  .measure-row {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: .3rem;
    padding: .25rem .55rem;
    border-bottom: 1px solid var(--edge);
  }
  .measure-row h3 { color: var(--dim); }
  .inspector-disclosure { border-bottom: 1px solid var(--edge); }
  .inspector-disclosure > summary {
    min-height: 32px;
    align-content: center;
    padding: 0 .55rem;
    color: var(--ink);
    font-size: .74rem;
    font-weight: 700;
    cursor: pointer;
  }
  button {
    background: var(--panel-raised);
    border: 1px solid var(--edge);
    border-radius: 6px;
    color: var(--ink);
    font: inherit;
    font-size: .78rem;
    padding: 0 .4rem;
    cursor: pointer;
    min-height: 32px;
    min-width: 32px;
  }
  button:hover:enabled { border-color: var(--hot); }
  button:disabled { opacity: .5; cursor: default; }
  .wall { align-items: center; font-size: .85rem; }
  .wall input { width: 6rem; padding: .35rem; background: var(--panel); color: var(--ink); border: 1px solid var(--edge); }
  .actions { display: flex; flex-wrap: wrap; gap: .25rem; padding: 0 .55rem .35rem; }
  .fail { padding: .3rem .55rem; color: var(--bad); }
  pre {
    margin: 0;
    padding: 0 .55rem .5rem;
    font-size: .74rem;
    line-height: 1.4;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }
</style>
