<script lang="ts">
  import { atomModel } from "../atomModel";
  import type { ElementInfo } from "../elements";
  import { t } from "../i18n.svelte";

  let { pinned, element }: { pinned: ElementInfo; element: ElementInfo } = $props();

  const pair = $derived([pinned, element].map((item) => ({ item, model: atomModel(item) })));
  const shellCount = $derived(Math.max(...pair.map(({ model }) => model.shells.length)));
</script>

<div class="comparison">
  <table>
    <caption>{t("Compare neutral atoms")}</caption>
    <thead>
      <tr>
        <th scope="col">{t("Property")}</th>
        {#each pair as { item } (item.z)}
          <th scope="col">{t(item.name)} <span>({item.symbol})</span></th>
        {/each}
      </tr>
    </thead>
    <tbody>
      <tr>
        <th scope="row">{t("Electrons")}</th>
        {#each pair as { model }}<td>{model.electrons}</td>{/each}
      </tr>
      {#each Array(shellCount) as _, i (i)}
        <tr>
          <th scope="row">n = {i + 1}</th>
          {#each pair as { model }}<td>{model.shells[i]?.electrons ?? 0}</td>{/each}
        </tr>
      {/each}
      <tr>
        <th scope="row">{t("Valence view")}</th>
        {#each pair as { item, model }}
          <td>
            {#if model.transition}
              {t("Period shell n = {n}: {count} electrons", { n: item.period, count: model.outer })}
              {#each model.inner as subshell}
                <span class="subshell">{subshell.name}<sup>{subshell.electrons}</sup></span>
              {/each}
            {:else}
              {model.outer} e⁻
            {/if}
          </td>
        {/each}
      </tr>
      {#if pair.some(({ model }) => model.predicted)}
        <tr>
          <th scope="row">{t("Configuration")}</th>
          {#each pair as { model }}<td>{model.predicted ? t("Theoretical electron configuration") : "—"}</td>{/each}
        </tr>
      {/if}
    </tbody>
  </table>
</div>

<style>
  .comparison { margin-top: 0.6rem; overflow-x: auto; }
  table { width: 100%; border-collapse: collapse; font-size: 0.8rem; }
  caption { text-align: left; font-weight: 700; padding-block: 0.25rem 0.45rem; }
  th, td { padding: 0.3rem 0.4rem; border-bottom: 1px solid var(--edge); text-align: left; }
  thead th { background: var(--panel-raised); }
  tbody th { color: var(--dim); }
  .subshell { display: inline-block; margin-inline-start: 0.25rem; }
</style>
