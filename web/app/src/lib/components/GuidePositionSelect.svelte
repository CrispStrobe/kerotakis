<script lang="ts">
  import { t } from "../i18n.svelte";
  import type { LessonGuidePosition } from "../worldState";

  let { position, onchange, compact, ontoggle, controls }: {
    position: LessonGuidePosition;
    onchange: (position: LessonGuidePosition) => void;
    compact: boolean;
    ontoggle: () => void;
    controls: string;
  } = $props();
</script>

<div class="guide-controls">
<label>
  {t("Guide position")}
  <select value={position} onchange={(event) => onchange(event.currentTarget.value as LessonGuidePosition)}>
    <option value="top">{t("Top")}</option>
    <option value="bottom">{t("Bottom")}</option>
    <option value="left">{t("Left")}</option>
    <option value="right">{t("Right")}</option>
  </select>
</label>
<button type="button" aria-expanded={!compact} aria-controls={controls} onclick={ontoggle}>
  {t(compact ? "Expand guide" : "Compact guide")}
</button>
</div>

<style>
  .guide-controls { display: flex; flex: none; flex-wrap: wrap; align-items: center; gap: .4rem; }
  button { min-height: 36px; border: 1px solid var(--edge); border-radius: 8px; padding: .2rem .5rem; background: var(--panel-raised); color: var(--ink); font: inherit; font-size: .75rem; cursor: pointer; }
  label {
    display: inline-flex;
    flex-wrap: wrap;
    align-items: center;
    gap: .3rem;
    color: var(--dim);
    font-size: .75rem;
  }
  select {
    max-width: 100%;
    min-height: 36px;
    padding: .2rem .4rem;
    border: 1px solid var(--edge);
    border-radius: 8px;
    background: var(--panel-raised);
    color: var(--ink);
    font: inherit;
  }
</style>
