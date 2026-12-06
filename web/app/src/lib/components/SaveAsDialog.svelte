<script lang="ts">
  import { onMount, untrack } from "svelte";
  import { t } from "../i18n.svelte";

  let { suggestedName, onsave, onclose }: {
    suggestedName: string;
    onsave: (name: string) => Promise<void>;
    onclose: () => void;
  } = $props();

  let dialog: HTMLDialogElement;
  let name = $state(untrack(() => suggestedName));
  let saving = $state(false);
  let error = $state("");

  onMount(() => dialog.showModal());

  async function submit(event: SubmitEvent) {
    event.preventDefault();
    if (saving || !name.trim()) return;
    saving = true;
    error = "";
    try {
      await onsave(name);
      dialog.close();
    } catch (reason) {
      if (reason instanceof DOMException && reason.name === "AbortError") return;
      error = String(reason instanceof Error ? reason.message : reason);
    } finally {
      saving = false;
    }
  }
</script>

<dialog bind:this={dialog} aria-labelledby="save-as-heading" onclose={onclose}
  oncancel={(event) => { if (saving) event.preventDefault(); }}
  onkeydown={(event) => event.stopPropagation()}>
  <form onsubmit={submit}>
    <h2 id="save-as-heading">{t("Save As…")}</h2>
    <label>{t("File name")} <input type="text" bind:value={name} maxlength="120" required /></label>
    {#if error}<p role="alert">{error}</p>{/if}
    <footer>
      <button type="button" disabled={saving} onclick={() => dialog.close()}>{t("cancel")}</button>
      <button type="submit" disabled={saving || !name.trim()}>{t("Save")}</button>
    </footer>
  </form>
</dialog>

<style>
  dialog { width: min(24rem, 90vw); padding: 1rem; color: var(--ink); background: var(--panel); border: 1px solid var(--edge); border-radius: 0.6rem; }
  dialog::backdrop { background: rgb(10 18 26 / 60%); }
  h2 { margin: 0 0 0.8rem; font-size: 1.1rem; }
  label { display: grid; gap: 0.3rem; }
  input, button { min-height: 40px; font: inherit; }
  footer { display: flex; justify-content: flex-end; gap: 0.5rem; margin-top: 0.8rem; }
</style>
