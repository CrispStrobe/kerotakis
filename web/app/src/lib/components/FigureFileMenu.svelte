<script lang="ts">
  import { onMount } from "svelte";
  import { saveDocument, shareDocument, svgToPng } from "../documentExport";
  import { t } from "../i18n.svelte";

  let { makeSvg, width, height, onclose }: {
    makeSvg: () => File;
    width: number;
    height: number;
    onclose: () => void;
  } = $props();

  let dialog: HTMLDialogElement;
  let error = $state("");
  let working = $state(false);
  const titleId = $props.id();

  onMount(() => dialog.showModal());

  async function run(action: "svg" | "png" | "share") {
    working = true;
    error = "";
    try {
      const file = makeSvg();
      if (action === "share") await shareDocument(file);
      else await saveDocument(action === "png" ? await svgToPng(file, width, height) : file);
      dialog.close();
    } catch (reason) {
      if (!(reason instanceof DOMException && reason.name === "AbortError")) {
        error = reason instanceof Error ? reason.message : String(reason);
      }
    } finally {
      working = false;
    }
  }
</script>

<dialog bind:this={dialog} aria-labelledby={titleId} onclose={onclose}
  oncancel={(event) => { if (working) event.preventDefault(); }}
  onkeydown={(event) => event.stopPropagation()}>
  <header>
    <h2 id={titleId}>{t("File")}</h2>
    <button type="button" aria-label={t("close")} onclick={() => dialog.close()} disabled={working}>×</button>
  </header>
  <div class="actions">
    <button type="button" onclick={() => void run("svg")} disabled={working}>{t("save SVG")}</button>
    <button type="button" onclick={() => void run("png")} disabled={working}>{t("save PNG")}</button>
    <button type="button" onclick={() => void run("share")} disabled={working}>{t("Share Image…")}</button>
  </div>
  {#if error}<p role="alert">{error}</p>{/if}
</dialog>

<style>
  dialog { width: min(22rem, 90vw); padding: 1rem; color: var(--ink); background: var(--panel); border: 1px solid var(--edge); border-radius: 0.6rem; }
  dialog::backdrop { background: rgb(10 18 26 / 60%); }
  header { display: flex; justify-content: space-between; align-items: center; gap: 1rem; }
  h2 { margin: 0; font-size: 1.1rem; }
  button { min-height: 44px; font: inherit; }
  .actions { display: grid; gap: 0.5rem; margin-top: 0.65rem; }
</style>
