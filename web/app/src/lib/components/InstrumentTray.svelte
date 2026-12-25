<script lang="ts">
  /**
   * Quick access, not the catalogue (GUI-101).
   *
   * This row used to be all twelve instruments in one non-wrapping strip.
   * That was already a compromise — twelve wrapped pills became five stacked
   * rows and pushed the bench off a narrow screen — but a row that scrolls
   * sideways only moves the problem: on a phone roughly half the tray sat
   * past the right edge, so the calorimeter and the Geiger counter were in
   * the DOM and absent from the product, and the row was still a second full
   * listing of everything the Geräteschrank already held.
   *
   * So it keeps four: the ones this learner reached for most recently,
   * seeded with the four commonest measurements the vessel dock does not
   * already carry. Four pills and the cupboard door fit without scrolling,
   * where five push the door off a 320 px screen — and the door is what the
   * row exists to lead to. Everything else — every instrument, every
   * apparatus, every kit, on shelves, with an (i) each — is one tap away
   * behind that button, which is why it sits INSIDE the row and costs no
   * vertical space.
   *
   * `look`, `thermometer` and `pH` are never offered here (GUI-103): the
   * dock carries those three on every vessel as fixed landmarks, and a row
   * of four that spent three slots repeating them would have left one slot
   * for the nine instruments that have nowhere else to be.
   *
   * The glyph is what makes the row scannable once you know it, but the name
   * stays beside it: a learner meeting a calorimeter for the first time
   * cannot be expected to recognise it from a symbol. Chemistry's own
   * notation does the work where it has some — pH, mL, λ are the names of
   * these measurements, not abbreviations of them.
   *
   * One row, one flow, nothing taken out of it (owner, German deploy:
   * "'Alle Geräte' overlays on top of the Messen pieces"). The door used
   * to be `position: sticky; right: 0`, which in a scrolling flex row
   * pins it to the right edge of the SCROLLPORT and lets the instruments
   * travel underneath it — so the pill that leads to everything sat on
   * top of the two pills it was meant to sit after. It is now simply the
   * last item in the row; when the row does not fit, the row scrolls, and
   * a scrolled row hides nothing behind anything. Same reason the hidden
   * names stopped being absolutely positioned: `.cupboard-door` was the
   * only positioned ancestor in this subtree, so every other button's
   * clipped label was resolving against IT.
   */
  import { scrollCue } from "../scrollCue";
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

<div class="instrument-tray" use:scrollCue role="group" aria-label={t("instruments for {vessel}", { vessel: v })}>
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
