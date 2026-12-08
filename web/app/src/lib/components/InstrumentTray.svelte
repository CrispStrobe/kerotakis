<script lang="ts">
  import { t } from "../i18n.svelte";
  import { INSTRUMENTS, instrumentCommand } from "../instruments";
  import { quickAccessRow } from "../instrumentRecents";
  import { instrumentSurface } from "../instrumentSurface.svelte";
  import ToolIcon from "./ToolIcon.svelte";
  let {
    vessel,
    busy,
    onmeasure,
  }: {
    vessel: number;
    busy: boolean;
    onmeasure: (line: string) => void;
  } = $props();

  const v = $derived(`v${vessel + 1}`);
  const tokens = INSTRUMENTS.map((item) => item.token);
  instrumentSurface.hydrate();
  const quick = $derived(
    quickAccessRow(instrumentSurface.recent, tokens)
      .flatMap((token) => INSTRUMENTS.filter((item) => item.token === token)),
  );

  function measure(token: string) {
    instrumentSurface.used(token, tokens);
    onmeasure(instrumentCommand(vessel, token));
  }
</script>

<div class="instrument-tray" role="group" aria-label={t("instruments for {vessel}", { vessel: v })}>
  {#each quick as inst (inst.token)}
    <button
      disabled={busy}
      data-token={inst.token}
      title={t(inst.label)}
      aria-label={t(inst.label)}
      onclick={() => measure(inst.token)}
    >
      <span class="glyph" aria-hidden="true"><ToolIcon name={inst.icon} /></span>
    </button>
  {/each}
  <!-- The door to everything else: last in the row, in flow, after the
       instruments rather than over them. -->
  <button
    class="cupboard-door"
    title={t("all equipment")}
    aria-label={t("all equipment")}
    onclick={() => (instrumentSurface.open = true)}
  >
    <span class="glyph" aria-hidden="true">▦</span>
  </button>
</div>

<style>
  .instrument-tray { display: flex; flex-wrap: wrap; align-items: center; gap: .2rem; }
  button {
    display: grid;
    place-items: center;
    width: 32px;
    height: 32px;
    padding: 0;
    border: 1px solid var(--edge);
    border-radius: 6px;
    color: var(--ink);
    background: var(--panel-raised);
    cursor: pointer;
  }
  button:hover:enabled { border-color: var(--cool); }
  button:disabled { opacity: .5; cursor: default; }
  .cupboard-door { color: var(--action); }
  .glyph { display: grid; place-items: center; font-size: 1rem; line-height: 1; }
  .glyph :global(svg) { width: 17px; height: 17px; margin: 0; }
  @media (max-width: 700px), (pointer: coarse) {
    button { width: 44px; height: 44px; }
  }
</style>
