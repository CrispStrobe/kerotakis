<script lang="ts">
  /**
   * The one cupboard (GUI-101).
   *
   * Instruments were offered in three places — the MESSEN strip, the
   * Geräteschrank and the vessel dock — with three different ideas of what
   * a tool is. This is the single surface all three collapse into: shelves
   * of rendered items, grouped by what the thing DOES, each with its name
   * under the picture and an (i) that says what the model computes and what
   * it does not.
   *
   * It owns no equipment knowledge. `equipmentCatalogue.ts` is the list, the
   * engine's catalog is the authority on what is reachable, and every
   * selection is handed straight to the handler that already existed for it.
   */
  import { t } from "../i18n.svelte";
  import ToolIcon from "./ToolIcon.svelte";
  import InfoPanel from "./InfoPanel.svelte";
  import InfoToggle from "./InfoToggle.svelte";
  import { equipmentAccess, requirement, type CatalogMap } from "../catalogProgress";
  import { equipmentMatches } from "../catalogSearch";
  import type { CatalogScope } from "../catalogScope";
  import type { LabMode } from "../worldState";
  import type { TwoVesselAction } from "../directActions";
  import { KINDS } from "../glassware";
  import {
    EQUIPMENT_GROUPS,
    GATED_IDS,
    GROUP_BLURBS,
    GROUP_LABELS,
    SHELF_ENTRIES,
    accessId,
    cupboardTally,
    deployedLabel,
    equipmentById,
    equipmentInfoRows,
    runEquipment,
    setSkinOf,
    type EquipmentEntry,
    type EquipmentGroup,
  } from "../equipmentCatalogue";

  let {
    target,
    targetLabel,
    catalog,
    mode,
    scope = "all",
    missionVerbs = [],
    apparatusOut,
    buretteOut,
    transferVerb,
    mixActive,
    busy = false,
    onvessel,
    onmeasure,
    onapparatus,
    ontransfer,
    onmix,
    onburette,
    onclose,
  }: {
    target: number;
    targetLabel: string;
    /** WORLD-003: what the ENGINE says is reachable, indexed by id. */
    catalog: CatalogMap;
    mode: LabMode;
    scope?: CatalogScope;
    missionVerbs?: string[];
    apparatusOut: string | null;
    buretteOut: boolean;
    transferVerb: TwoVesselAction | null;
    mixActive: boolean;
    busy?: boolean;
    onvessel: (kind: string) => void;
    onmeasure: (line: string) => void;
    onapparatus: (verb: string, preset?: Record<string, string | number>) => void;
    ontransfer: (verb: TwoVesselAction) => void;
    onmix: () => void;
    onburette: () => void;
    onclose: () => void;
  } = $props();

  let filter = $state("");
  /** One explanation at a time: several open panels is the wall of text the
   * (i) exists to prevent. */
  let openInfo = $state<string | null>(null);
  const panelId = (id: string) => `cupboard-info-${id}`;

  /**
   * The purpose line, as a tooltip rather than a third line on the tile.
   *
   * A kit row printed three things — picture, name, and the sentence that
   * says what the kit is FOR — in a 6 rem column, which is a name and then
   * four two-word lines of prose under it. The sentence is worth keeping;
   * it is just an answer to "what is this one", not part of picking the
   * magnet out of a shelf of six.
   *
   * So the row is picture + name, and the purpose reaches the learner
   * twice: here on pointer and focus, and as the first line of the (i)
   * panel. `title=` alone would cover a mouse and nothing else, so this
   * follows the journal's tooltip — a tap PINS it, because a tap is the
   * only "hover" a touch screen has, and the pin times out so it can
   * never sit over the shelves.
   */
  let tip = $state<string | null>(null);
  let pinned: ReturnType<typeof setTimeout> | undefined;
  function hint(text: string | null): void {
    clearTimeout(pinned);
    tip = text;
  }
  function pin(text: string): void {
    hint(text);
    pinned = setTimeout(() => {
      if (tip === text) tip = null;
    }, 2600);
  }
  $effect(() => () => clearTimeout(pinned));

  const tally = $derived(cupboardTally((id) => equipmentAccess(catalog, id, mode).available));
  const accessOf = (entry: EquipmentEntry) => equipmentAccess(catalog, accessId(entry), mode);
  const inScope = (entry: EquipmentEntry) => {
    const id = accessId(entry);
    if (scope === "all") return true;
    if (scope === "mission") return missionVerbs.includes(id);
    // The mode is inside the lookup now, so the guard that used to stand
    // here is the same answer said twice.
    return equipmentAccess(catalog, id, mode).available;
  };
  /**
   * One slot per tool, under its laboratory name — GUI-111.
   *
   * There used to be a chip here that renamed five of these slots after the
   * activity kits that skin them: Chromatograph became Papierchromatograph,
   * Bunsenbrenner became Kerze und Docht. The owner asked for it to go, and
   * the audit agreed: it was a whole-cupboard switch that changed five
   * labels, and a reader who did not already know what it did had no way to
   * find out except by pressing it.
   *
   * The laboratory name is the one that stays, for three reasons: it is the
   * name the engine grammar, the catalog ids and the codex all use; it is
   * the general tool, and naming a general operator after one classroom
   * special case understates what it does; and the kit name has somewhere
   * better to live. Which is here — the filter still searches BOTH
   * vocabularies, so typing "Kerze" finds the burner and typing
   * "Papierchromatographie" finds the chromatograph, and the (i) panel
   * names the kit outright and lists its parts.
   */
  const alsoKnownAs = (entry: EquipmentEntry): string => {
    const other = entry.aliasOf === undefined ? setSkinOf(entry.id) : equipmentById(entry.aliasOf);
    // Both vocabularies AND both languages. The tool's own English source
    // text is already in the haystack (`equipmentMatches` searches `title`
    // and `blurb` unlocalised); until GUI-111 the kit's was not, so a
    // German reader could find the burner by typing "Kerze" and an English
    // one could not find it by typing "candle and wick".
    return other ? `${other.name} ${other.blurb} ${t(other.name)} ${t(other.blurb)}` : "";
  };
  const shown = $derived(
    SHELF_ENTRIES.filter((entry) =>
      inScope(entry)
      && equipmentMatches(
        { verb: accessId(entry), title: entry.name, blurb: entry.blurb },
        filter,
        t(entry.name),
        `${t(entry.blurb)} ${t(entry.boundary)} ${alsoKnownAs(entry)}`,
      )),
  );
  const inGroup = (group: EquipmentGroup) => shown.filter((entry) => entry.group === group);
  const vesselNames = {
    beaker: "beaker",
    flask: "Erlenmeyer flask",
    tube: "test tube",
    cylinder: "cylinder",
    crucible: "crucible",
  };
  const vessels = $derived(Object.entries(vesselNames).filter(([kind, name]) =>
    equipmentMatches({ verb: kind, title: name, blurb: "vessels" }, filter, t(name), t("vessels")),
  ));
  const deployment = $derived({ apparatusOut, buretteOut, transferVerb, mixActive });
  const requirementLabel = (id: string) => {
    const count = requirement(catalog, id);
    // Silent rather than guessing while the engine has not answered.
    if (count === null) return "";
    return count === 1 ? t("after one mission") : t("after {count} missions", { count });
  };
  /** The transfer verbs and the mixer pick their own vessels on the bench,
   * so while one is armed the selected vessel is not where the next thing
   * goes and the target card would be a wrong answer rather than a quiet one. */
  const namesNextTarget = $derived(transferVerb === null && !mixActive);

  function choose(entry: EquipmentEntry) {
    runEquipment(entry, target, { onmeasure, onapparatus, ontransfer, onmix, onburette });
    onclose();
  }
</script>

<div
  class="scrim"
  role="presentation"
  onclick={onclose}
  onkeydown={(event) => event.key === "Escape" && onclose()}
>
  <dialog
    open
    class="cupboard"
    aria-modal="true"
    aria-labelledby="cupboard-title"
    data-catalogue={tally.total}
    onclick={(event) => event.stopPropagation()}
  >
    <header>
      <span class="mark" aria-hidden="true">▦</span>
      <span class="titles">
        <h2 id="cupboard-title">{t("equipment")}</h2>
      </span>
      {#if tally.show}
        <b title={t("{available} of {total} instruments unlocked", { available: tally.available, total: tally.total })}>{tally.available}/{tally.total}</b>
      {/if}
      <button class="icon-close" aria-label={t("close")} title={t("close")} onclick={onclose}>×</button>
    </header>

    <div class="controls">
      <label class="equipment-search">
        <span aria-hidden="true">⌕</span>
        <input bind:value={filter} placeholder={t("filter…")} aria-label={`${t("filter…")} ${t("equipment")}`} />
        {#if filter}<button type="button" onclick={() => (filter = "")} aria-label={t("clear")}>×</button>{/if}
      </label>
      {#if mode !== "sandbox"}
        <p class="lead">{t("Complete investigations to earn permanent access to more instruments.")}</p>
      {/if}
    </div>

    <div class="shelves">
      {#if vessels.length > 0}
        <section class="shelf vessel-shelf" aria-labelledby="vessel-shelf-title">
          <h3 id="vessel-shelf-title">{t("vessels")}</h3>
          <div class="shelf-items">
            {#each vessels as [kind, name] (kind)}
              <button
                class="item vessel-item"
                data-vessel-kind={kind}
                disabled={busy}
                onclick={() => { onvessel(kind); onclose(); }}
              >
                <svg viewBox="0 0 100 140" aria-hidden="true">
                  <path d={KINDS[kind]?.glass} />
                </svg>
                <span>{t(name)}</span>
              </button>
            {/each}
          </div>
          <span class="board" aria-hidden="true"></span>
        </section>
      {/if}
      {#if namesNextTarget && shown.length > 0}
        <p class="target-card">
          <span class="target-orbit" aria-hidden="true"><span></span></span>
          <span><small>{t("next instrument installs on")}</small><strong>v{target + 1} · {t(targetLabel)}</strong></span>
        </p>
      {/if}
      {#each EQUIPMENT_GROUPS as group (group)}
        {@const entries = inGroup(group)}
        {#if entries.length > 0}
          <section class="shelf" aria-label={`${t(GROUP_LABELS[group])} — ${t(GROUP_BLURBS[group])}`}>
            <!-- A two-word heading is a label, not an answer to "what is on
                 this shelf". The sentence reaches a pointer here and a touch
                 screen through the same pinned tip the items use. -->
            <h3
              title={t(GROUP_BLURBS[group])}
              onpointerenter={() => hint(t(GROUP_BLURBS[group]))}
              onpointerleave={() => hint(null)}
              onpointerdown={() => pin(t(GROUP_BLURBS[group]))}
            ><span>{t(GROUP_LABELS[group])}</span><small>{entries.length}</small></h3>
            <div class="shelf-items">
              {#each entries as entry (entry.id)}
                {@const entryAccess = accessOf(entry)}
                {@const badge = deployedLabel(entry, deployment)}
                <div class="slot" class:open={openInfo === entry.id}>
                  <button
                    class="item"
                    data-tool={entry.id}
                    class:locked={!entryAccess.available}
                    class:deployed={badge !== null}
                    aria-pressed={badge !== null}
                    disabled={busy || !entryAccess.available}
                    title={t(entry.blurb)}
                    onpointerenter={() => hint(t(entry.blurb))}
                    onpointerleave={() => hint(null)}
                    onfocus={() => hint(t(entry.blurb))}
                    onblur={() => hint(null)}
                    onpointerdown={() => pin(t(entry.blurb))}
                    onclick={() => choose(entry)}
                  >
                    <!-- GUI-115 — the plate first, then the compartment.
                         The name is a label on the front of the niche and
                         the device stands below it, on the compartment
                         floor. The plate is where the (i) square lands, so
                         the drawing never has to give a corner up. -->
                    <span class="item-plate">
                      <span class="item-name">{t(entry.name)}</span>
                    </span>
                    <!-- The tickets go ABOVE the device, not below it. A
                         ticket in the flow after the drawing lifts that one
                         tile's drawing off the compartment floor while its
                         neighbours' stay down, and a shelf row whose feet
                         disagree is the thing `unlevelRows` fails on. Above
                         it, the drawing is still the last item with
                         `margin-top: auto`, so every foot lands on the same
                         line whatever the tile carries. -->
                    {#if entryAccess.loaned}<span class="loaned-label">{t("mission kit")}</span>{/if}
                    {#if !entryAccess.available}<span class="locked-label">⌁ {requirementLabel(accessId(entry))}</span>{/if}
                    <span class="item-render">
                      <ToolIcon name={entry.render.name} />
                    </span>
                    {#if badge}<span class="deployed-label">{t(badge)}</span>{/if}
                  </button>
                  <!-- GUI-110: in the tile's corner, not on a row of its
                       own under every tool. -->
                  <InfoToggle
                    placement="corner"
                    expanded={openInfo === entry.id}
                    controls={panelId(entry.id)}
                    label={t("about {name}", { name: t(entry.name) })}
                    onclick={() => (openInfo = openInfo === entry.id ? null : entry.id)}
                  />
                </div>
                {#if openInfo === entry.id}
                  <div class="slot-info">
                    <p class="purpose">{t(entry.blurb)}</p>
                    <InfoPanel id={panelId(entry.id)} rows={equipmentInfoRows(entry, t)} />
                  </div>
                {/if}
              {/each}
            </div>
            <span class="board" aria-hidden="true"></span>
          </section>
        {/if}
      {/each}
      {#if shown.length === 0 && vessels.length === 0}
        <p class="empty-scope">
          {#if scope === "mission" && missionVerbs.length === 0}
            {t("This mission needs no additional cabinet equipment.")}
          {:else}
            {t("nothing matches that filter")}
          {/if}
        </p>
      {/if}
    </div>
    {#if tip}<p class="tip" aria-hidden="true">{tip}</p>{/if}
  </dialog>
</div>

<style>
  .scrim { position: fixed; inset: 0; z-index: 84; display: grid; place-items: center; padding: 1rem; background: var(--scrim); backdrop-filter: blur(10px) saturate(1.12); }
  .cupboard { position: relative; width: min(56rem, 96vw); max-height: 92vh; margin: 0; padding: 0; display: flex; flex-direction: column; overflow: hidden; border: 1px solid color-mix(in srgb, var(--action) 40%, var(--edge)); border-radius: 23px; color: var(--ink); background: var(--surface); box-shadow: 0 28px 80px var(--overlay-shadow); }
  header { display: flex; align-items: center; gap: .75rem; padding: .9rem 1rem; background: linear-gradient(110deg, color-mix(in srgb, var(--action) 15%, var(--surface)), color-mix(in srgb, var(--instrument) 10%, var(--surface))); }
  .mark { width: 40px; height: 40px; display: grid; place-items: center; flex: none; border-radius: 12px; color: var(--on-accent); background: linear-gradient(145deg, var(--action), var(--instrument)); font-size: 1.2rem; }
  .titles { min-width: 0; display: grid; gap: .05rem; }
  h2 { margin: 0; font-size: 1.05rem; }
  h2::first-letter { text-transform: uppercase; }
  header b { margin-left: auto; color: var(--instrument); font-size: .72rem; }
  .controls { display: grid; gap: .5rem; padding: .7rem 1rem .2rem; }
  .lead { margin: 0; color: var(--dim); font-size: .67rem; line-height: 1.35; }
  .target-card { display: flex; align-items: center; gap: .6rem; margin: 0 0 .65rem; padding: .5rem .6rem; border: 1px solid color-mix(in srgb, var(--instrument) 30%, var(--edge)); border-radius: 13px; background: color-mix(in srgb, var(--instrument) 8%, var(--surface-raised)); }
  .target-card > span:last-child { min-width: 0; display: flex; flex-direction: column; }
  .target-card small { color: var(--instrument); font-size: .55rem; font-weight: 800; letter-spacing: .08em; text-transform: uppercase; }
  .target-card strong { overflow: hidden; font-size: .72rem; text-overflow: ellipsis; white-space: nowrap; }
  .target-orbit { width: 28px; height: 28px; display: grid; place-items: center; flex: none; border: 1px solid color-mix(in srgb, var(--instrument) 45%, transparent); border-radius: 50%; }
  .target-orbit span { width: 8px; height: 8px; border: 2px solid var(--surface); border-radius: 50%; background: var(--instrument); box-shadow: 0 0 0 2px var(--instrument); }
  .equipment-search { min-height: 38px; display: grid; grid-template-columns: auto 1fr auto; align-items: center; gap: .4rem; padding: 0 .55rem; border: 1px solid var(--edge); border-radius: 11px; color: var(--dim); background: var(--surface-raised); }
  .equipment-search:focus-within { border-color: var(--primary); box-shadow: 0 0 0 2px color-mix(in srgb, var(--primary) 18%, transparent); }
  .equipment-search input { min-width: 0; border: 0; outline: 0; color: var(--ink); background: transparent; font: inherit; font-size: .72rem; }
  .equipment-search input::placeholder { color: var(--dim); }
  .equipment-search button { width: 25px; height: 25px; border: 0; border-radius: 50%; color: var(--dim); background: transparent; cursor: pointer; font-size: 1rem; }
  .shelves { min-height: 0; padding: .5rem 1rem 1.1rem; overflow-y: auto; }
  /* A shelf, drawn as one: the items stand ON a board rather than floating
     in a grid, because "which shelf is it on" is the question the grouping
     is answering and a bare grid does not ask it. */
  .shelf { margin-bottom: 1.2rem; }
  .shelf h3 { display: flex; align-items: center; justify-content: space-between; margin: 0 0 .4rem; color: var(--dim); font-size: .62rem; font-weight: 800; letter-spacing: .07em; text-transform: uppercase; }
  .shelf h3 small { min-width: 1.35rem; padding: .12rem .3rem; border-radius: 999px; background: var(--surface-raised); text-align: center; }
  /* GUI-115 — the shelf as a place rather than a grid.
     The items stand INSIDE a back panel that is darker than the cabinet
     around it, and the board is that panel's front lip: a bright top face
     and a shaded underside, so the eye reads a board seen slightly from
     above rather than a divider rule. The panel and the lip are one piece,
     which is why the board's top margin went and the panel's bottom
     corners are square. */
  .shelf-items { display: grid; grid-template-columns: repeat(auto-fill, minmax(7.6rem, 1fr)); gap: .4rem; align-items: stretch; padding: .45rem .4rem .5rem; border-radius: 12px 12px 3px 3px; background: linear-gradient(180deg, color-mix(in srgb, var(--ink) 8%, var(--surface)), color-mix(in srgb, var(--ink) 3%, var(--surface))); box-shadow: inset 0 9px 15px -11px var(--shadow); }
  .board { display: block; height: 9px; border-radius: 0 0 5px 5px; background: linear-gradient(180deg, color-mix(in srgb, var(--action) 30%, var(--surface-raised)) 0 45%, color-mix(in srgb, var(--ink) 16%, var(--surface-raised)) 45% 100%); box-shadow: 0 4px 9px var(--shadow); }
  /* GUI-110 — the (i) lives in this box, not under it.

     The slot used to be a column: the tool tile, then a 2.15 x 40 px info
     button on a row of its own. Five shelves of tools meant five rows of
     cabinet spent on a control most visits never press, which is what the
     owner met as "the (i) buttons ... occupy that much room".

     `InfoToggle`'s corner variant keeps a 44 px BUTTON — the hit area is
     not reduced by one pixel — and paints a 19 px mark inside it. The tile
     has to give that corner up in exchange.

     GUI-115 — a cupboard of devices, not a wall of text.

     Measured on the deployed cupboard: a 118 x 84 tile carrying a 34 x 34
     portrait, which is 11.7% of the tile, and the drawing inside that
     portrait was 24 x 24, which is 5.8%. Everything else was the name and
     the padding around it. The picture was there, correctly drawn, and too
     small to be the thing you see — the same defect as the lone vessel
     that occupied 3.9% of the bench.

     So the tile is turned on its head. It is a compartment now:

       - a NAME PLATE across the top, `min-height: 44px`, which is exactly
         the corner the (i) needs. The (i) no longer costs the drawing a
         corner, because the corner it takes belongs to the plate; the
         plate's right padding keeps the name itself clear of the mark.
         `infoOverDrawing` in the browser audit still passes, and passes
         for a better reason than before.
       - the DEVICE below it, `min(100%, 9rem)` wide and square, pushed
         to the compartment floor by `margin-top: auto` so that every tool
         on a shelf stands on the same line however long its name ran.
       - the drawing FILLS that square. `ToolIcon` is an 18x18 viewBox, so
         a square box means the painted extent is the box and the share
         below is not flattered by a padded container.

     The stroke is pinned with `non-scaling-stroke`: `stroke-width: 1.3` in
     an 18-unit viewBox is 1.3/18 of the box, which is a hairline at 16 px
     and a 7.9 px slab at 120 px. Held at 2.4 CSS px it reads as the same
     hand at every size the grid produces.

     The column minimum went 6.8rem -> 7.6rem: six columns on the 896 px
     dialog instead of seven, so the plate has room for a German compound
     on two lines rather than four. */
  .slot { position: relative; min-width: 0; display: flex; flex-direction: column; }
  .item { position: relative; width: 100%; flex: 1; display: flex; flex-direction: column; gap: .25rem; padding: .3rem .35rem .45rem; overflow: hidden; border: 1px solid var(--edge); border-radius: 12px; color: var(--ink); background: linear-gradient(180deg, color-mix(in srgb, var(--surface-raised) 88%, var(--surface)), var(--surface)); box-shadow: inset 0 10px 16px -13px var(--shadow); cursor: pointer; font: inherit; text-align: left; }
  .item:hover:not(:disabled) { border-color: var(--action); transform: translateY(-2px); box-shadow: 0 7px 16px var(--shadow); }
  .item.deployed { border-color: var(--action); background: color-mix(in srgb, var(--action) 9%, var(--surface)); }
  .item.locked, .item:disabled { opacity: .78; filter: saturate(.55); cursor: not-allowed; }
  .item.locked:hover { transform: none; border-color: var(--edge); box-shadow: none; }
  .vessel-shelf .shelf-items { grid-template-columns: repeat(auto-fit, minmax(min(100%, 7.6rem), 1fr)); }
  .vessel-item { align-items: center; justify-content: flex-end; gap: .15rem; min-height: 64px; padding: .3rem; text-align: center; font-size: .72rem; }
  .vessel-item svg { width: 30px; height: 40px; color: var(--action); }
  .vessel-item path { fill: none; stroke: currentColor; stroke-width: 2; vector-effect: non-scaling-stroke; stroke-linecap: round; stroke-linejoin: round; }
  /* The plate is the (i)'s corner as much as it is the caption, so its
     right padding is the 44 px square plus a hair. */
  .item-plate { min-height: 44px; display: block; padding: .18rem 2.85rem .1rem .25rem; }
  /* `hyphens: auto` BEFORE `overflow-wrap`, or a 67 px plate renders
     "chromatograp / h": anywhere-breaking is the last resort, not the
     first. The document's `lang` is what makes the hyphenation dictionary
     load, and the shell sets it per locale. */
  .item-name { display: block; font-size: .6rem; line-height: 1.22; hyphens: auto; overflow-wrap: break-word; }
  .item-render { position: relative; container-type: inline-size; width: min(100%, 9rem); aspect-ratio: 1; flex: none; margin: auto auto 0; display: grid; place-items: center; color: var(--action); }
  .item-render :global(svg) { width: 100%; height: 100%; margin: 0; vertical-align: 0; }
  .item-render :global(.toolicon path) { stroke-width: 2.4; vector-effect: non-scaling-stroke; }
  /* The device stands on something: a soft contact patch at the foot of
     the drawing, the same idea GUI-114 gave the bench. */
  .item-render::after { content: ""; position: absolute; left: 14%; right: 14%; bottom: -1px; height: 7px; border-radius: 50%; background: radial-gradient(closest-side, var(--shadow), transparent); }
  /* Bottom left since GUI-115: the top right belongs to the (i), and the
     bottom right is where a right-handed thumb rests on a phone. */
  .deployed-label { position: absolute; bottom: .3rem; left: .3rem; padding: .12rem .3rem; border-radius: 999px; color: var(--on-accent); background: var(--action); font-size: .45rem; font-weight: 800; letter-spacing: .04em; text-transform: uppercase; }
  /* Between the plate and the device, never in place of it: a locked tool
     keeps its picture, and see the markup for why they are not below it. */
  .locked-label { align-self: flex-start; max-width: 100%; margin: 0 .1rem .1rem; padding: .16rem .3rem; border-radius: 7px; color: var(--dim); background: color-mix(in srgb, var(--surface-raised) 90%, transparent); font-size: .5rem; font-weight: 800; line-height: 1.2; }
  .loaned-label { align-self: flex-start; max-width: 100%; margin: 0 .1rem .1rem; padding: .16rem .3rem; border-radius: 999px; color: var(--instrument); background: color-mix(in srgb, var(--instrument) 10%, var(--surface)); font-size: .46rem; font-weight: 800; letter-spacing: .04em; text-transform: uppercase; }
  /* The explanation takes the whole row: a sentence in a 6 rem column is a
     column of two-word lines. */
  .slot-info { grid-column: 1 / -1; }
  .purpose { margin: .3rem .2rem .1rem; color: var(--dim); font-size: .68rem; line-height: 1.35; }
  .empty-scope { margin: 1rem .2rem; color: var(--dim); font-size: .72rem; line-height: 1.4; }
  /* Anchored to the dialog's foot and inset on both sides, so a purpose
     sentence can never widen the cupboard: it wraps inside the tooltip.
     Below the shelves rather than beside the tile, because a tile is 6 rem
     wide and the sentence is not. */
  .tip { position: absolute; left: .6rem; right: .6rem; bottom: .5rem; z-index: 6; margin: 0; padding: .4rem .55rem; border: 1px solid color-mix(in srgb, var(--action) 30%, var(--edge)); border-radius: 10px; color: var(--ink); background: color-mix(in srgb, var(--surface-raised) 94%, var(--action)); box-shadow: 0 6px 18px var(--shadow); font-size: .68rem; line-height: 1.35; }
  @media (max-width: 30rem) {
    /* Full-bleed on a phone — and the scrim loses its padding with it, or a
       100vw dialog centred inside a padded grid hangs 1rem off each edge and
       widens the page it is sitting on. */
    .scrim { padding: 0; }
    .cupboard { width: 100vw; max-height: 100vh; border-radius: 0; }
    /* No column override here any more. The tile's own 7.6rem minimum
       already yields exactly two columns at 320 px — measured, 138 x 187
       with a 125 px device in it — and a third column would leave the
       name plate about 30 px of text beside its 44 px corner. Two wide
       compartments is also the right answer for a phone: the device is
       bigger there than it is on the desktop grid. The side padding comes
       in a little to pay for the back panel the shelves gained. */
    .shelves { padding-inline: .7rem; }
  }
</style>
