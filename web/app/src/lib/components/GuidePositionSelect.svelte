<script lang="ts">
  import { t } from "../i18n.svelte";
  import type { LessonGuidePosition } from "../worldState";

  let { label, position, onchange }: {
    label: string;
    position: LessonGuidePosition;
    onchange: (position: LessonGuidePosition) => void;
  } = $props();
</script>

<label>
  {label}
  <select value={position} onchange={(event) => onchange(event.currentTarget.value as LessonGuidePosition)}>
    <option value="top">{t("Top")}</option>
    <option value="bottom">{t("Bottom")}</option>
    <option value="left">{t("Left")}</option>
    <option value="right">{t("Right")}</option>
  </select>
</label>

<style>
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
