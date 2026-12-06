<script lang="ts">
  import { t } from "../i18n.svelte";
  import { lessonProse } from "../lessonProse";
  import { levelLabel } from "../catalogEntry";
  import { missionDistrictId, missionId, nextUnlockedMission, remainingMissions, storyDistricts, type MissionSummary } from "../storyProgress";
  import CaseBoard from "./CaseBoard.svelte";

  let {
    missions,
    completed,
    active = null,
    caseBriefed,
    oncasebriefed,
    onstart,
    onabandon,
  }: {
    missions: MissionSummary[];
    completed: ReadonlySet<string>;
    active?: string | null;
    caseBriefed: boolean;
    oncasebriefed: () => void;
    onstart: (file: string) => void;
    /** End the active mission without recording it, staying in the library so
     * another can be chosen. */
    onabandon?: () => void;
  } = $props();

  let confirmingAbandon = $state(false);

  const districts = $derived(storyDistricts(missions, completed));
  const nextMission = $derived(nextUnlockedMission(missions, completed, active));
  const suggestedId = $derived(missionDistrictId(missions, completed, nextMission) ?? "discovery-hall");
  let selectedId = $state<string | null>(null);
  const selected = $derived(districts.find((district) => district.id === (selectedId ?? suggestedId)) ?? districts[0]);
  const completedCount = $derived(completed.size);
</script>

<div class="guided-overview">
  {#if nextMission && active === null}
    <button class="next-investigation" onclick={() => onstart(nextMission.file)}>
      <small>{t("next investigation")}</small>
      <strong>{t(nextMission.name)}</strong><span aria-hidden="true">→</span>
    </button>
  {:else if !nextMission && missions.length > 0}
    <span class="all-complete">✓ {t("all missions complete")}</span>
  {/if}
  {#if active !== null && onabandon}
    {#if confirmingAbandon}
      <div class="abandon-confirm" role="group" aria-label={t("abandon mission")}>
        <small>{t("End this mission? It will not be recorded as complete, and your bench keeps everything on it.")}</small>
        <div>
          <button class="abandon" onclick={() => { confirmingAbandon = false; onabandon(); }}>{t("abandon mission")}</button>
          <button class="abandon-cancel" onclick={() => (confirmingAbandon = false)}>{t("cancel")}</button>
        </div>
      </div>
    {:else}
      <button class="abandon" onclick={() => (confirmingAbandon = true)}>{t("abandon mission")}</button>
    {/if}
  {/if}
</div>

<div class="map-and-board">
  <nav class="campus" aria-label={t("campus districts")}>
    {#each districts as district (district.id)}
      {@const remaining = remainingMissions(district.minimumCompleted, completedCount)}
      <button
        class="district"
        class:selected={selected?.id === district.id}
        class:locked={!district.unlocked}
        aria-pressed={selected?.id === district.id}
        onclick={() => (selectedId = district.id)}
      >
        <span class="district-icon" aria-hidden="true">{district.unlocked ? district.icon : "⌁"}</span>
        <span class="district-copy">
          <strong>{t(district.name)}</strong>
          <small>
            {#if district.unlocked}
              {t("{done} of {total} complete", { done: district.completed, total: district.missions.length })}
            {:else}
              {remaining === 1
                ? t("complete one more mission to enter")
                : t("complete {count} more missions to enter", { count: remaining })}
            {/if}
          </small>
        </span>
        {#if district.completed === district.missions.length && district.missions.length > 0}
          <span class="district-done" aria-label={t("district complete")}>✓</span>
        {/if}
      </button>
    {/each}
  </nav>

  {#if selected}
    <section class="mission-board" aria-live="polite">
      {#if selected.id === "discovery-hall" && selected.unlocked && selected.missions.length >= 4}
        <CaseBoard
          missions={selected.missions}
          {completed}
          {active}
          briefed={caseBriefed}
          onbriefed={oncasebriefed}
          {onstart}
        />
      {:else if selected.id === "discovery-hall" && selected.missions.length === 0}
        <div class="lock-panel"><span aria-hidden="true">◌</span><h3>{t("Case file is syncing…")}</h3><p>{t("Missions are downloading. The sandbox is ready now.")}</p></div>
      {:else}
        <div class="district-title">
          <span class="large-icon" aria-hidden="true">{selected.icon}</span>
          <div>
            <span class="eyebrow">{selected.unlocked ? t("district open") : t("district locked")}</span>
            <h2>{t(selected.name)}</h2>
            <p>{t(selected.description)}</p>
          </div>
        </div>

        {#if selected.unlocked}
          <div class="mission-list">
            {#each selected.missions as mission, index (mission.file)}
              {@const done = completed.has(missionId(mission.file))}
              {@const running = active === missionId(mission.file)}
              <article class:done class:running style={`--delay:${index * 45}ms`}>
                <span class="mission-status" aria-hidden="true">{done ? "✓" : running ? "●" : String(index + 1).padStart(2, "0")}</span>
                <div>
                  <span class="topic">{done ? t("mission complete") : running ? t("mission in progress") : t(mission.topic ?? "more")}</span>
                  <h3>{t(mission.name)}</h3>
                  {#if mission.progress}<span class="mission-progress">{t(levelLabel(mission.progress))}</span>{/if}
                  {#if mission.blurb}<p>{lessonProse(mission.blurb_key, mission.blurb)}</p>{/if}
                </div>
                <button onclick={() => onstart(mission.file)}>
                  {running ? t("continue mission") : done ? t("replay mission") : t("launch mission")}
                  <span aria-hidden="true">→</span>
                </button>
              </article>
            {/each}
          </div>
        {:else}
          {@const remaining = remainingMissions(selected.minimumCompleted, completedCount)}
          <div class="lock-panel">
            <span aria-hidden="true">⌁</span>
            <h3>{t("The route is still being surveyed")}</h3>
            <p>{remaining === 1
              ? t("Complete one more mission anywhere in the open districts to unlock this route.")
              : t("Complete {count} more missions anywhere in the open districts to unlock this route.", { count: remaining })}</p>
          </div>
        {/if}
      {/if}
    </section>
  {/if}
</div>

<style>
  .guided-overview {
    display: flex;
    flex-wrap: wrap;
    align-items: flex-start;
    gap: .75rem;
    margin-bottom: .75rem;
  }
  .eyebrow, .topic { color: var(--discovery); font-size: .66rem; font-weight: 850; letter-spacing: .08em; text-transform: uppercase; }
  .district-title p { margin: 0; color: var(--dim); font-size: .88rem; }
  .next-investigation { max-width: 17rem; display: grid; grid-template-columns: 1fr auto; gap: .1rem .65rem; padding: .55rem .75rem; border: 1px solid color-mix(in srgb, var(--discovery) 35%, var(--edge)); border-radius: 13px; color: var(--ink); background: var(--surface); cursor: pointer; text-align: left; }
  .next-investigation small { grid-column: 1; color: var(--discovery); font-size: .58rem; font-weight: 850; letter-spacing: .08em; text-transform: uppercase; }
  .next-investigation strong { grid-column: 1; overflow: hidden; font-size: .72rem; text-overflow: ellipsis; white-space: nowrap; }
  .next-investigation span { grid-column: 2; grid-row: 1 / 3; align-self: center; color: var(--discovery); }
  .all-complete { color: var(--success); font-size: .72rem; font-weight: 850; }
  .abandon { padding: .45rem .7rem; border: 1px solid color-mix(in srgb, var(--danger) 40%, var(--edge)); border-radius: 12px; color: var(--danger); background: var(--surface); cursor: pointer; font: inherit; font-size: .7rem; font-weight: 800; }
  .abandon-cancel { padding: .45rem .7rem; border: 1px solid var(--edge); border-radius: 12px; color: var(--ink); background: var(--surface); cursor: pointer; font: inherit; font-size: .7rem; font-weight: 800; }
  .abandon-confirm { max-width: 17rem; display: grid; gap: .35rem; }
  .abandon-confirm small { color: var(--dim); font-size: .64rem; line-height: 1.3; }
  .abandon-confirm div { display: flex; gap: .35rem; }
  .map-and-board { display: grid; grid-template-columns: minmax(13rem, 1fr) minmax(0, 3fr); gap: 1rem; }
  .campus { display: flex; flex-direction: column; gap: .45rem; }
  .district { position: relative; z-index: 1; min-height: 48px; display: grid; grid-template-columns: 32px 1fr auto; align-items: center; gap: .75rem; padding: .65rem .8rem; border: 1px solid var(--edge); border-radius: 16px; color: var(--ink); background: color-mix(in srgb, var(--surface) 92%, transparent); cursor: pointer; text-align: left; transition: transform 180ms ease, border-color 180ms ease, box-shadow 180ms ease; }
  .district:hover, .district.selected { border-color: var(--primary); box-shadow: 0 10px 24px var(--shadow); }
  .district.selected { background: color-mix(in srgb, var(--primary) 8%, var(--surface)); }
  .district.locked { opacity: .68; filter: saturate(.65); }
  .district-icon { width: 32px; height: 32px; display: grid; place-items: center; border-radius: 15px; color: var(--on-accent); background: linear-gradient(145deg, var(--primary), var(--instrument)); font-size: 1.3rem; box-shadow: 0 5px 13px color-mix(in srgb, var(--primary) 24%, transparent); }
  .locked .district-icon { color: var(--dim); background: var(--surface-raised); box-shadow: none; }
  .district-copy { min-width: 0; display: grid; gap: .15rem; }
  .district-copy strong { font-size: .9rem; }
  .district-copy small { color: var(--dim); font-size: .68rem; }
  .district-done { width: 24px; height: 24px; display: grid; place-items: center; border-radius: 50%; color: var(--on-accent); background: var(--success); font-weight: 900; }
  .mission-board { min-width: 0;  }
  .district-title { display: flex; gap: .9rem; padding-bottom: 1rem; }
  .large-icon { flex: 0 0 54px; height: 54px; display: grid; place-items: center; border-radius: 18px; color: var(--action); background: color-mix(in srgb, var(--action) 12%, var(--surface)); font-size: 1.45rem; }
  h2 { margin: .15rem 0 .3rem; font-size: 1.35rem; }
  .mission-list { display: grid; gap: .65rem; }
  article { display: grid; grid-template-columns: 40px 1fr auto; align-items: center; gap: .8rem; padding: .8rem; border: 1px solid var(--edge); border-radius: 16px; background: color-mix(in srgb, var(--surface-raised) 58%, var(--surface)); animation: arrive 300ms both; animation-delay: var(--delay); }
  @keyframes arrive { from { opacity: 0; transform: translateY(7px); } }
  article.done { border-color: color-mix(in srgb, var(--success) 44%, var(--edge)); }
  article.running { border-color: var(--discovery); box-shadow: inset 4px 0 var(--discovery); }
  .mission-status { width: 36px; height: 36px; display: grid; place-items: center; border-radius: 12px; color: var(--primary); background: color-mix(in srgb, var(--primary) 10%, var(--surface)); font-size: .72rem; font-weight: 900; }
  .done .mission-status { color: var(--on-accent); background: var(--success); }
  article h3 { margin: .15rem 0; font-size: .9rem; }
  .mission-progress { display: inline-block; margin: 0 0 .2rem; padding: .12rem .42rem; border-radius: 999px; color: var(--primary); background: color-mix(in srgb, var(--primary) 10%, transparent); font-size: .62rem; font-weight: 800; }
  article p { max-width: 38rem; margin: 0; color: var(--dim); font-size: .7rem; }
  article button { min-height: 38px; border: 0; border-radius: 11px; color: var(--on-accent); background: var(--primary); cursor: pointer; font-weight: 800; }
  article button { display: flex; align-items: center; gap: 1rem; padding: 0 .75rem; }
  .lock-panel { min-height: 15rem; display: grid; place-items: center; align-content: center; padding: 2rem; border: 1px dashed var(--edge); border-radius: 20px; color: var(--dim); text-align: center; }
  .lock-panel span { color: var(--primary); font-size: 2.2rem; }
  .lock-panel h3 { margin: .6rem 0 .25rem; color: var(--ink); }
  .lock-panel p { max-width: 25rem; margin: 0; font-size: .82rem; }
  @media (max-width: 760px) {
    .map-and-board { grid-template-columns: 1fr; }
    .campus { flex-direction: row; overflow-x: auto; padding-bottom: .25rem; }
    .district { flex: 0 0 10rem; }
    .abandon-confirm { max-width: none; }
    article { grid-template-columns: 36px 1fr; }
    article button { grid-column: 1 / -1; justify-content: space-between; }
  }
</style>
