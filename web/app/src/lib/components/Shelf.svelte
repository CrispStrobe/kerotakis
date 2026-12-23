<script lang="ts">
  import { scrollCue } from "../scrollCue";
  import { typesetFormulaTokens } from "../formula";
  import type { ShelfItem } from "../session.svelte";
  import { amountUnits, suggestedAmount, type AmountUnit } from "../amounts";
  import {
    SOLUTION_UNITS,
    concentrationOptions,
    defaultConcentration,
    normaliseConcentration,
    shelfVisibleAt,
    solutionCommand,
  } from "../solutions";
  import { reagentMatches } from "../catalogSearch";
  import SpeciesChip from "./SpeciesChip.svelte";
  import { i18n, t } from "../i18n.svelte";
  import { stepAmount } from "../stepAmount";
  import { available, shelfAccess, type CabinetStatus, type CatalogMap } from "../catalogProgress";
  import { stockRemaining } from "../storyStock";
  import { isExhausted, lockNote, stockBadge, type StockLevels } from "../shelfStock";
  import type { LabMode } from "../worldState";
  import type { CatalogScope } from "../catalogScope";
  import { deriveShelfRoles, ROLE_LABELS, REAGENT_ROLES, type ReagentRole } from "../reagentRoles";
  import EVERYDAY from "../everyday.json";
  import InfoPanel from "./InfoPanel.svelte";
  import InfoToggle from "./InfoToggle.svelte";
  import type { InfoRow } from "../infoPanel";

  let {
    items,
    register,
    target,
    targetCapacityMl = 400,
    onadd,
    kit = null,
    catalog,
    cabinet,
    scope = "all",
    mode = "sandbox",
    completed = 0,
    stockUsed = {},
    bottles = {},
    focusRequest = null,
  }: {
    items: ShelfItem[];
    register: string;
    target: number;
    targetCapacityMl?: number;
    onadd: (line: string) => void;
    /** During a lesson: the reagents its own commands use. */
    kit?: string[] | null;
    /** WORLD-003: the engine's answer about what is reachable, by id. */
    catalog: CatalogMap;
    /** Whether that answer ever arrived. Required, not defaulted: an
     * unanswered cabinet and one still in flight look identical from
     * `catalog` alone, and guessing wrong is what the note under a locked
     * bottle would be lying about. */
    cabinet: CabinetStatus;
    scope?: CatalogScope;
    mode?: LabMode;
    completed?: number;
    stockUsed?: Readonly<Record<string, number>>;
    /** BRD-002: the engine's own finite bottles, from the scene. A key
     * that is absent here is an unlimited supply, in every mode. */
    bottles?: StockLevels;
    focusRequest?: { key: string; nonce: number } | null;
  } = $props();

  /**
   * Named apart from the markup's own `access` const, which shadows it.
   *
   * It asks `shelfAccess` rather than `access` because the mode decides
   * this before the catalog gets a say: Sandbox gates nothing, and a
   * catalog that has not answered has not refused. Reading the raw lookup
   * here and defaulting its null to "unavailable, minimum 0" is what put a
   * lock on every bottle in Sandbox and printed "unlocks after 0 completed
   * missions" underneath.
   */
  const access_ = (key: string) => shelfAccess(catalog, key, mode);

  let query = $state("");
  const visible = $derived(items.filter((item) => {
    if (!shelfVisibleAt(register, item)) return false;
    if (scope === "all") return true;
    if (scope === "mission") return kit?.includes(item.key) ?? false;
    if (mode === "sandbox") return true;
    return available(catalog, item.key);
  }));
  let open = $state<string | null>(null);
  /**
   * GUI: which item has its explanation showing. Separate from `open`,
   * which is the amount form, because the two answer different questions —
   * "how much of this do I add" and "what IS this" — and a learner reading
   * the second should not have to arm the first to do it. One at a time,
   * like `open`, so the shelf never grows several essays at once.
   */
  let info = $state<string | null>(null);
  const infoPanelId = (key: string) => `shelf-info-${key}`;
  // Placeholders only: `toggle` and the focus request both reset these from
  // `suggestedAmount(…, register)` before the form is shown.
  let amountValue = $state(0.1);
  let amountUnit = $state<AmountUnit>("mol");
  // E1: "" is the pure compound; "custom" reveals a typed field.
  let concentration = $state("");
  let customConcentration = $state("");
  function chosenConcentration(): string {
    return concentration === "custom" ? customConcentration : concentration;
  }
  function resetConcentration(item: ShelfItem) {
    concentration = defaultConcentration(register, item.key);
    customConcentration = "";
    if (concentration && item.phase !== "liquid") amountUnit = "mL";
    // A stock bottle is measured as a solution: never a drop or a pinch.
    if (item.stock && !(SOLUTION_UNITS as readonly string[]).includes(amountUnit)) amountUnit = "mL";
  }

  /** One tap narrows to a phase; the chips only exist when useful. */
  let phase = $state<string | null>(null);
  // The chips are sorted as they are shown. `phase` itself stays the
  // English wire value — it is a key, and `filtered` compares it below.
  const phases = $derived(
    [...new Set(visible.map((s) => s.phase))].sort((a, b) =>
      t(a).localeCompare(t(b), i18n.locale),
    ),
  );
  $effect(() => {
    if (phase && !phases.includes(phase)) phase = null;
  });

  /**
   * GUI-093: the chemistry axis beside the phase one. Roles are derived
   * from engine data (see reagentRoles.ts) over the whole catalogue, so a
   * material can be classified by the components it names, and the chips
   * then offer only the roles the visible shelf actually contains.
   */
  let role = $state<ReagentRole | null>(null);
  const roleIndex = $derived(deriveShelfRoles(items));
  const rolesOf = (key: string): readonly ReagentRole[] => roleIndex.get(key) ?? [];
  const roles = $derived(
    REAGENT_ROLES.filter((candidate) =>
      // i18n-ok: `candidate` is a role key, not a rendered string, and the
      // chips keep REAGENT_ROLES' pedagogical order in every language
      // rather than re-sorting acid/base/salt alphabetically per locale.
      visible.some((item) => rolesOf(item.key).includes(candidate)),
    ),
  );
  $effect(() => {
    if (role && !roles.includes(role)) role = null;
  });

  const filtered = $derived(
    visible.filter((s) => {
      if (phase && s.phase !== phase) return false;
      if (role && !rolesOf(s.key).includes(role)) return false;
      const q = query.trim().toLowerCase();
      if (!q) return true;
      return reagentMatches(s, q, t(s.name));
    }),
  );

  /**
   * GUI-093, second half: the shelf is LAID OUT by role, not merely
   * filterable by one. The chips answer "show me only the acids"; the
   * headings answer the question a learner asks before they know what to
   * ask for, which is "what kinds of thing are on this shelf".
   *
   * One heading per bottle, not several. A species can hold more than one
   * role — citric acid is an acid and an organic — and filing it under
   * both would make the shelf longer than the cabinet and the tally below
   * it a lie. The first role in `REAGENT_ROLES` order is the primary one,
   * and that order is pedagogical rather than alphabetical (see
   * `reagentRoles.ts`), so a substance lands under the most useful thing
   * it is. The other roles are not lost: the chips still find it, and the
   * (i) panel names every one of them under "chemical family".
   */
  const primaryRole = (key: string): ReagentRole => rolesOf(key)[0] ?? "unsorted";
  /** GUI-140: the bottles a first experiment needs stand in front, whatever
   * their chemistry; the list is short and in the order one would reach. */
  const everydayRank = new Map(EVERYDAY.map((key, index) => [key, index]));
  const grouped = $derived.by(() => {
    const byRole = new Map<ReagentRole, ShelfItem[]>();
    const front: ShelfItem[] = [];
    for (const item of filtered) {
      if (everydayRank.has(item.key)) {
        front.push(item);
        continue;
      }
      const key = primaryRole(item.key);
      const bucket = byRole.get(key);
      if (bucket) bucket.push(item);
      else byRole.set(key, [item]);
    }
    // i18n-ok: `REAGENT_ROLES` is a layout rank, not a rendered string. The
    // headings are translated where they are drawn; the ORDER is the same
    // in every language on purpose, so the acids do not migrate down a
    // French shelf because "acides" sorts differently from "Säuren".
    front.sort((a, b) => (everydayRank.get(a.key) ?? 0) - (everydayRank.get(b.key) ?? 0));
    const groups: { role: ReagentRole | "everyday"; label: string; items: ShelfItem[] }[] =
      REAGENT_ROLES.filter((r) => byRole.has(r)).map((r) => ({
        role: r,
        label: ROLE_LABELS[r],
        items: byRole.get(r) ?? [],
      }));
    if (front.length) groups.unshift({ role: "everyday", label: "to start with", items: front });
    return groups;
  });
  /**
   * Headings only while they are telling the reader something. A shelf
   * narrowed to one role already carries its heading in the pressed chip,
   * and a shelf with a single group would spend a whole row saying what
   * every bottle underneath it already says.
   */
  const grouping = $derived(role === null && grouped.length > 1);

  const stockLabel = (count: number) => count === 1 ? t("one use left") : t("{count} uses left", { count });
  const capabilityLabel = (capability: ShelfItem["capability"]) => capability === "modeled_reaction"
    ? t("modeled reaction")
    : capability === "modeled_activity"
      ? t("modeled activity")
    : capability === "modeled_observation"
      ? t("modeled observation")
      : capability === "identity_only"
        ? t("identity and dose only")
        : null;
  const percent = (value: number) => `${(value * 100).toLocaleString(i18n.locale, { maximumFractionDigits: 2 })}%`;
  const range = (lower: number, upper: number) => lower === upper
    ? percent(lower)
    : `${percent(lower)}–${percent(upper)}`;
  const basisLabel = (basis: NonNullable<ShelfItem["material_details"]>["basis"]) => ({
    mass_fraction: t("by mass"),
    mole_fraction: t("by amount of substance"),
    volume_fraction: t("by volume"),
  })[basis];
  /**
   * What the species chip has always said in a `title`, in text a finger
   * can reach. Silence is not a clearance: an unassessed species says so.
   * Returns null only where the safety matrix has a row and it is empty,
   * which is the one case with nothing to report.
   */
  const hazardLine = (item: ShelfItem): string | null => {
    if (item.hazard_assessed === false) return t("hazards unassessed");
    const hazards = item.hazards ?? [];
    return hazards.length > 0 ? hazards.map((hazard) => t(hazard)).join(" · ") : null;
  };

  /**
   * Everything the row no longer says, as `<dl>` rows.
   *
   * A fact with no answer is left out rather than shown empty: an
   * appearance nobody recorded and a hazard row that is genuinely blank are
   * both silence, and a panel of "—" teaches a learner to stop reading it.
   */
  function speciesRows(item: ShelfItem): InfoRow[] {
    const rows: InfoRow[] = [{ term: t("physical state"), detail: t(item.phase) }];
    if (item.appearance) rows.push({ term: t("visual appearance"), detail: t(item.appearance) });
    const families = rolesOf(item.key);
    if (families.length > 0) {
      rows.push({
        term: t("chemical family"),
        detail: families.map((family) => t(ROLE_LABELS[family])).join(" · "),
      });
    }
    const computes = capabilityLabel(item.capability);
    if (computes) {
      rows.push({
        term: t("what the model computes"),
        detail: computes,
        // The two capabilities that are a LIMIT keep their colour; a fully
        // modeled species says so in plain ink.
        tone: item.capability === "modeled_activity"
          ? "info"
          : item.capability === "identity_only" ? "warn" : undefined,
      });
    }
    const hazards = hazardLine(item);
    if (hazards) rows.push({ term: t("safety labels"), detail: hazards, tone: "danger" });
    const recipe = item.material_details;
    if (recipe) {
      rows.push({
        term: t("recipe confidence"),
        detail: `${t(recipe.confidence)} · ${basisLabel(recipe.basis)}`,
      });
      rows.push(...recipe.components.map((component) => ({
        term: t(component.key.replace(/_/g, " ")),
        detail: range(component.lower, component.upper),
      })));
      if (recipe.unresolved) {
        rows.push({
          term: t("unresolved matter"),
          detail: range(recipe.unresolved.lower, recipe.unresolved.upper),
          tone: "warn" as const,
        });
      }
      if (recipe.preparation) {
        rows.push({ term: t("preparation"), detail: t(recipe.preparation), block: true });
      }
      if (recipe.lot_assumptions.length > 0) {
        rows.push({ term: t("lot assumptions"), detail: recipe.lot_assumptions.join("; "), block: true });
      }
      rows.push({ term: t("recipe source"), detail: recipe.source_id, block: true });
    }
    // `stockBadge` answers null for a level it has nothing to say about,
    // and a row whose value is empty is worse than no row: it teaches the
    // reader that the panel sometimes has nothing in it.
    const badge = stockBadge(bottles[item.key], t);
    if (badge) rows.push({ term: t("in the bottle"), detail: badge });
    const itemAccess = access_(item.key);
    if (mode === "story" && itemAccess.available && !itemAccess.loaned) {
      rows.push({ term: t("shelf stock"), detail: stockLabel(stockRemaining(item, stockUsed)) });
    }
    return rows;
  }

  function toggle(item: ShelfItem) {
    if (open === item.key) {
      open = null;
      return;
    }
    open = item.key;
    const suggested = suggestedAmount(item.phase, targetCapacityMl, register);
    amountValue = suggested.value;
    amountUnit = suggested.unit;
    resetConcentration(item);
  }

  let handledFocus = -1;
  $effect(() => {
    if (!focusRequest || focusRequest.nonce === handledFocus) return;
    const item = items.find((candidate) => candidate.key === focusRequest.key);
    if (!item) return;
    handledFocus = focusRequest.nonce;
    query = t(item.name);
    phase = null;
    role = null;
    open = item.key;
    const suggested = suggestedAmount(item.phase, targetCapacityMl, register);
    amountValue = suggested.value;
    amountUnit = suggested.unit;
    resetConcentration(item);
  });

  function add(item: ShelfItem, amount: string) {
    const a = amount.trim();
    if (!a) return;
    const c = chosenConcentration();
    if (c && !normaliseConcentration(c)) return;
    onadd(solutionCommand(target, item.key, a, c));
    open = null;
  }
</script>

<section class="shelf" aria-label={t("reagent shelf")}>
  <input
    type="search"
    placeholder={t("find a substance…")}
    aria-label={t("find a substance")}
    bind:value={query}
  />
  <!-- One rail, not a stack. The two axes wrapped to four rows of chips on
       a phone and pushed the shelf itself below the fold, so the filter was
       larger than the thing it filtered. They remain two radiogroups in
       this order, so the DOM order — and therefore the tab order — is
       exactly what it was; they are laid side by side in a single
       horizontal scroller instead of each wrapping onto new lines. -->
  {#if phases.length > 1 || roles.length > 1}
    <div class="filter-rail" use:scrollCue>
      {#if phases.length > 1}
        <div class="phases" role="radiogroup" aria-label={t("phase filter")}>
          {#each phases as p (p)}
            <button
              data-phase={p}
              role="radio"
              aria-checked={phase === p}
              class:on={phase === p}
              onclick={() => (phase = phase === p ? null : p)}
            >
              {t(p)}
            </button>
          {/each}
        </div>
      {/if}
      {#if roles.length > 1}
        <div class="roles" role="radiogroup" aria-label={t("role filter")}>
          {#each roles as r (r)}
            <button
              data-role={r}
              role="radio"
              aria-checked={role === r}
              class:on={role === r}
              onclick={() => (role = role === r ? null : r)}
            >
              {t(ROLE_LABELS[r])}
            </button>
          {/each}
        </div>
      {/if}
    </div>
  {/if}
  <!-- One bottle. Rendered from two places — under a role heading and
       in the flat list — so the row itself can have exactly one
       definition. Duplicating ninety lines of markup to add headings is
       how the two copies drift. -->
  {#snippet shelfRow(item: ShelfItem)}
  {@const access = access_(item.key)}
  {@const assessed = item.hazard_assessed !== false}
  {@const hazards = hazardLine(item)}
  {@const remaining = mode === "story" ? stockRemaining(item, stockUsed) : Number.POSITIVE_INFINITY}
  {@const bottle = bottles[item.key]}
  {@const emptyBottle = isExhausted(bottle)}
  <!-- An engine-empty bottle is depleted whatever the mode says: a
       mission kit cannot loan what the ledger no longer holds. -->
  {@const depleted = emptyBottle || (access.available && !access.loaned && remaining === 0)}
  {@const usable = access.available && !depleted}
  <li data-phase={item.phase} data-role={primaryRole(item.key)}>
    <!-- The row carries identity and nothing else: chip, name, formula,
         and the two states that change what a tap will DO (a mission
         loan, an empty bottle). Everything descriptive moved behind the
         (i) — with all of it inline the row wrapped to three lines per
         substance, and a shelf of ~90 of them was mostly badge. -->
    <div class="row">
      <button
        class="species"
        class:locked={!access.available}
        class:depleted
        aria-expanded={open === item.key}
        aria-disabled={!usable}
        draggable={usable}
        ondragstart={(e) => {
          if (!usable) return;
          e.dataTransfer?.setData(
            "application/x-kero-species",
            JSON.stringify({ key: item.key, phase: item.phase }),
          );
        }}
        onclick={() => toggle(item)}
      >
        <SpeciesChip {item} />
        <span class="name">{t(item.name)}</span>
        <span class="formula">{typesetFormulaTokens(item.formula)}</span>
      <!-- GUI-093: the warning arrives at CHOOSING time rather than at
           pouring time. It is a glyph and not a word because this row is
           ninety rows long and was already "mostly badge" once; the
           sentence it stands for is the label a screen reader hears and
           the tooltip a pointer finds, and it is in full under the (i).

           Three states, and the middle one is the whole point. An
           assessed hazard wears the triangle. A species nobody has
           assessed wears a question mark, in dim ink rather than
           alarming ink, because "we have not looked" is not a warning.
           A species assessed as carrying no hazard wears NOTHING —
           silence has to mean "checked, clean" for either mark to mean
           anything, which is exactly why unassessed may not be allowed
           to look like it. -->
      {#if hazards}
        <span
          class="hazard"
          class:unassessed={!assessed}
          aria-label={hazards}
          title={hazards}
        >{assessed ? "\u26a0" : "?"}</span>
      {/if}
        {#if access.loaned}<span class="loan">{t("mission kit")}</span>{/if}
        {#if emptyBottle}<span class="bottle out">{t("empty")}</span>{/if}
        {#if !access.available}<span class="lock" aria-hidden="true">⌁</span>{/if}
      </button>
      <InfoToggle
        expanded={info === item.key}
        controls={infoPanelId(item.key)}
        label={t("about {name}", { name: t(item.name) })}
        onclick={() => (info = info === item.key ? null : item.key)}
      />
    </div>
    {#if info === item.key}
      <InfoPanel id={infoPanelId(item.key)} rows={speciesRows(item)} />
    {/if}
    {#if open === item.key}
      {#if usable}
        <form
          class="amounts"
          aria-label={t("amount of {name}", { name: t(item.name) })}
          onsubmit={(e) => {
            e.preventDefault();
            add(item, `${amountValue}${amountUnit}`);
          }}
        >
          <!-- The captions are gone, not the names: "Stoffmenge" and
               "Einheit" each cost a whole row above a control that a
               screen reader still hears through `aria-label`, and that
               a sighted reader can already tell apart by shape. Tab
               order is unchanged: −, value, +, unit, add. -->
          <div class="stepper">
            <button
              type="button"
              class="step"
              aria-label={t("less")}
              onclick={() => (amountValue = stepAmount(amountValue, -1))}
            >−</button>
            <input
              type="number"
              min="0.000001"
              step="any"
              required
              aria-label={t("amount")}
              bind:value={amountValue}
            />
            <button
              type="button"
              class="step"
              aria-label={t("more")}
              onclick={() => (amountValue = stepAmount(amountValue, 1))}
            >+</button>
          </div>
          <select aria-label={t("unit")} bind:value={amountUnit}>
            {#each concentration || item.stock ? SOLUTION_UNITS : amountUnits(register, item.phase) as unit (unit)}
              <option value={unit}>{unit}</option>
            {/each}
          </select>
          {#if concentrationOptions(register, item.key).length}
            <select aria-label={t("concentration")} bind:value={concentration}>
              {#each concentrationOptions(register, item.key) as option (option.token)}
                <option value={option.token}>{option.token || t("pure substance")}</option>
              {/each}
              <option value="custom">{t("custom concentration")}</option>
            </select>
            {#if concentration === "custom"}
              <input
                type="text"
                required
                aria-label={t("concentration, e.g. 37% or 1M")}
                placeholder={t("37% / 1M")}
                aria-invalid={customConcentration !== "" && !normaliseConcentration(customConcentration)}
                bind:value={customConcentration}
              />
            {/if}
          {/if}
          <button class="add-amount" type="submit">{t("add")}</button>
          {#if item.phase === "liquid"}
            <!-- Short enough to share a line. The sentence it was is
                 still here, as the tooltip. -->
            <small title={t("selected vessel capacity: {capacity} mL", { capacity: targetCapacityMl })}>
              {t("vessel: {capacity} mL", { capacity: targetCapacityMl })}
            </small>
          {/if}
        </form>
      {:else if !access.available}
        <p class="stock-lock">{lockNote(access, t, cabinet)}</p>
      {:else if emptyBottle}
        <p class="stock-lock depleted-note">{t("This bottle is empty — the lab would refuse the pour. Stock the shelf again to keep going.")}</p>
      {:else}
        <p class="stock-lock depleted-note">{t("This bottle is empty. Mission kits still supply required materials, and permanent stock refills after a new discovery.")}</p>
      {/if}
    {/if}
  </li>
  {/snippet}
  {#if grouping}
    <div class="groups">
      {#each grouped as group (group.role)}
        <section class="group" aria-labelledby={`shelf-group-${group.role}`}>
          <h4 id={`shelf-group-${group.role}`} class="group-head">
            <span class="group-name">{t(group.label)}</span>
            <span class="group-count">{group.items.length}</span>
          </h4>
          <ul>
            {#each group.items as item (item.key)}{@render shelfRow(item)}{/each}
          </ul>
        </section>
      {/each}
    </div>
  {:else}
    <ul>
      {#each filtered as item (item.key)}{@render shelfRow(item)}{/each}
    {#if filtered.length === 0}
      <!-- An empty shelf has two very different reasons, and only one of
           them is about the filter. The "unlocked" scope asks `available`,
           which answers no for everything while the catalogue is silent —
           so a Story learner whose engine never answered was shown "nothing
           on the shelf matches" over a cabinet of 188 bottles, with the
           filter apparently to blame. Say which it is. -->
      <li class="none">
        {cabinet === "unanswered"
          ? t("The supply cabinet did not answer, so nothing here is known to be unlocked — the journal says what went wrong.")
          : t("nothing on the shelf matches")}
      </li>
    {/if}
    </ul>
  {/if}
  <p class="tally">
    {t("{shown} of {total} substances", { shown: filtered.length, total: items.length })}
  </p>
</section>

<style>
  .shelf {
    display: flex;
    flex-direction: column;
    min-height: 0;
  }
  /* The rail scrolls; the groups inside it never wrap. `flex: none` on the
     chips matters as much as `nowrap` — without it they shrink to fit and
     "Oxidationsmittel" becomes an ellipsis instead of scrolling.

     `flex: none` on the RAIL is not cosmetic either, and it is the fix for
     the owner's report that "Feststoff", "Flüssigkeit" and "Gas" were
     drawn over the bottles. A horizontal scroller is a scroll container in
     both axes, so its automatic minimum HEIGHT is zero; as a flex item of
     this column it was then shrunk in proportion with everything else. The
     list below it has thousands of pixels of content, so the negative free
     space was thousands of pixels, and the rail's share of it was more
     than the rail: measured at 390 px and 320 px wide it stood 5 px tall
     with 23 px chips inside, which is exactly a row of phase words clipped
     to a sliver and sharing pixels with the first reagent row. The list is
     the only thing here that may absorb the shrink. */
  .filter-rail {
    display: flex;
    align-items: center;
    flex: none;
    flex-wrap: nowrap;
    /* Without this the scroller reports its content's min-content width up
       to the pane and the 320px page gains a horizontal scrollbar — the
       overflow has to happen HERE, which is the whole point of the rail. */
    min-width: 0;
    gap: 0.5rem;
    margin: 0.4rem 0.65rem 0;
    padding-bottom: 0.28rem;
    overflow-x: auto;
    overscroll-behavior-x: contain;
    scrollbar-width: thin;
  }
  .phases {
    display: flex;
    flex: none;
    flex-wrap: nowrap;
    gap: 0.25rem;
    margin: 0;
  }
  /* Both chip rows also carry the touch minimum the cabinet rail directly
     above them already carries. They are the same kind of control — "what
     is this cabinet showing" — and a 23 px chip beside a 44 px one was
     both the harder target and the smaller word. */
  .filter-rail button {
    flex: none;
    min-height: 2.75rem;
    white-space: nowrap;
  }
  .phases button {
    --phase-color: var(--primary);
    background: color-mix(in srgb, var(--phase-color) 7%, var(--surface));
    border: 1px solid color-mix(in srgb, var(--phase-color) 35%, var(--edge));
    border-radius: 999px;
    color: color-mix(in srgb, var(--phase-color) 76%, var(--ink));
    font: inherit;
    font-size: 0.74rem;
    padding: 0.15rem 0.6rem;
    cursor: pointer;
  }
  .phases button.on {
    color: var(--ink);
    border-color: var(--phase-color);
    background: color-mix(in srgb, var(--phase-color) 18%, var(--surface));
    box-shadow: inset 0 0 0 1px color-mix(in srgb, var(--phase-color) 28%, transparent);
  }
  .phases button[data-phase="liquid"] { --phase-color: var(--instrument); }
  .phases button[data-phase="gas"] { --phase-color: var(--discovery); }
  .phases button[data-phase="solid"] { --phase-color: var(--action); }
  /* The chemistry axis reads as a second row of the same chip, one step
     quieter than the phase row above it: the phase filter is where the
     eye lands first, and two equally loud rows would compete. */
  .roles {
    display: flex;
    flex: none;
    flex-wrap: nowrap;
    gap: 0.25rem;
    margin: 0;
  }
  /* A hairline where the axes meet, so one long row still reads as two
     questions rather than eleven unrelated chips. */
  .phases + .roles {
    border-left: 1px solid var(--edge);
    padding-left: 0.5rem;
  }
  .roles button {
    --role-color: var(--dim);
    background: transparent;
    border: 1px dashed color-mix(in srgb, var(--role-color) 40%, var(--edge));
    border-radius: 999px;
    color: color-mix(in srgb, var(--role-color) 80%, var(--ink));
    font: inherit;
    font-size: 0.72rem;
    padding: 0.12rem 0.55rem;
    cursor: pointer;
  }
  .roles button.on {
    color: var(--ink);
    border-style: solid;
    border-color: var(--role-color);
    background: color-mix(in srgb, var(--role-color) 16%, var(--surface));
  }
  .roles button[data-role="acid"] { --role-color: var(--warning); }
  .roles button[data-role="base"] { --role-color: var(--instrument); }
  .roles button[data-role="oxidiser"],
  .roles button[data-role="reducer"] { --role-color: var(--discovery); }
  .roles button[data-role="metal"] { --role-color: var(--action); }
  .roles button[data-role="indicator"] { --role-color: var(--primary); }
  /* "Unsorted" is a gap in the data, not a category — it stays grey so it
     never reads as a chemical family of its own. */
  .roles button[data-role="unsorted"] { --role-color: var(--dim); font-style: italic; }
  .none {
    hyphens: auto;
    overflow-wrap: anywhere;
    color: var(--dim);
    font-size: 0.8rem;
    padding: 0.6rem 0.8rem;
    list-style: none;
  }
  /* GUI-121 — the count does not give way; the shelf above it does.
     Without `flex: none` the tally is a shrinkable flex item like the
     group list beside it, and at 200% text zoom it was shrunk out of the
     cabinet entirely: "323 von 323 Stoffen" measured 286 x 0, below the
     bottom of `.shelf-pane` and clipped by its `overflow: hidden`. The
     list is the thing with a scroller and `min-height: 0`; it is the one
     that should absorb the squeeze. */
  .tally {
    flex: none;
    margin: 0;
    padding: 0.35rem 0.8rem 0.6rem;
    color: var(--dim);
    font-size: 0.7rem;
    border-top: 1px solid var(--edge);
  }
  input[type="search"] {
    margin: 0.65rem;
    background: var(--panel-raised);
    border: 1px solid var(--edge);
    border-radius: 11px;
    color: var(--ink);
    font: inherit;
    font-size: 0.85rem;
    padding: 0.55rem 0.7rem;
    min-height: 44px;
  }
  input[type="search"]:focus {
    border-color: var(--primary);
    box-shadow: 0 0 0 3px color-mix(in srgb, var(--primary) 13%, transparent);
  }
  ul {
    list-style: none;
    margin: 0;
    padding: 0 0.65rem 0.8rem;
    overflow-y: auto;
  }
  /* GUI-093. When the headings are drawn the SCROLLER moves out here, to
     the one element that owns every group: the comment on `.filter-rail`
     explains why the list must stay the only flex item that absorbs the
     shrink, and with a `<ul>` per group that is no longer a `<ul>`. The
     inner lists give their overflow back so a group cannot grow a scrollbar
     of its own inside the one that already exists. */
  /* GUI-122 — a floor under the shrink, not a change to who absorbs it.
     The list is still the one flex item that gives way, but once the pane
     itself scrolls (see `.shelf-pane`) an unfloored list shrinks to
     nothing and the cabinet becomes a column of rails over no bottles at
     all. 120 px is a LAYOUT minimum — about two rows of shelf — so it is
     px rather than rem and does not double with the reader's type; at
     100% the list is many times taller than this and nothing changes. */
  .shelf > ul {
    min-height: 120px;
  }
  .groups {
    min-height: 120px;
    padding-bottom: 0.4rem;
    overflow-y: auto;
  }
  .groups ul {
    padding-bottom: 0.1rem;
    overflow: visible;
  }
  /* Sticky, because a shelf of ninety bottles scrolls past its own heading
     in two flicks and "which of these am I looking at" is the question the
     heading exists to answer. */
  .group-head {
    position: sticky;
    top: 0;
    z-index: 1;
    display: flex;
    align-items: baseline;
    gap: 0.35rem;
    margin: 0;
    padding: 0.42rem 0.65rem 0.24rem;
    background: linear-gradient(var(--surface) 78%, transparent);
    color: var(--dim);
    font-size: 0.56rem;
    font-weight: 850;
    letter-spacing: 0.06em;
    text-transform: uppercase;
  }
  .group-count {
    padding: 0 0.26rem;
    border-radius: 5px;
    background: color-mix(in srgb, var(--dim) 14%, transparent);
    font-size: 0.52rem;
    font-weight: 800;
    letter-spacing: 0;
  }
  .group:first-child .group-head { padding-top: 0.2rem; }
  /* The honest gap reads as one: same italic the `unsorted` chip wears. */
  .group[aria-labelledby$="unsorted"] .group-head { font-style: italic; }
  /* The hazard mark. Two glyphs, three states — the third is no glyph at
     all, and it is the reason the unassessed one may not borrow this
     colour. `flex: none` so a long substance name cannot squeeze it away,
     which would turn a warning into an ellipsis. */
  .hazard {
    flex: none;
    min-width: 0.85rem;
    padding: 0.04rem 0.16rem;
    border-radius: 5px;
    color: var(--warning);
    background: color-mix(in srgb, var(--warning) 13%, transparent);
    font-size: 0.6rem;
    font-weight: 900;
    line-height: 1.2;
    text-align: center;
  }
  .hazard.unassessed {
    color: var(--dim);
    background: color-mix(in srgb, var(--dim) 12%, transparent);
    font-weight: 800;
  }
  .row {
    display: flex;
    align-items: stretch;
    gap: 0.3rem;
    margin-bottom: 0.32rem;
  }
  .species {
    --phase-color: var(--primary);
    width: 100%;
    display: flex;
    /* Still allowed to wrap, but it rarely has to now that the capability
       badge and the stock counts sit behind the (i): chip + a German name
       + a formula is one line for almost everything on the shelf. Wrapping
       stays the fallback because truncating a chemical name — which is what
       `nowrap` would do to "Natriumhydrogencarbonat" — hides the one word
       the reader actually needs. */
    flex-wrap: wrap;
    align-items: center;
    gap: 0.5rem;
    margin-bottom: 0.32rem;
    background: color-mix(in srgb, var(--phase-color) 5%, var(--surface-raised));
    border: 1px solid color-mix(in srgb, var(--phase-color) 13%, transparent);
    border-left: 3px solid color-mix(in srgb, var(--phase-color) 72%, var(--edge));
    border-radius: 11px;
    color: var(--ink);
    font: inherit;
    font-size: 0.85rem;
    text-align: left;
    padding: 0.55rem 0.6rem;
    cursor: pointer;
    min-height: 40px;
    /* The row is the flexible half of `.row`; the (i) beside it is fixed. */
    flex: 1;
    min-width: 0;
    margin-bottom: 0;
  }
  li[data-phase="liquid"] .species { --phase-color: var(--instrument); }
  li[data-phase="gas"] .species { --phase-color: var(--discovery); }
  li[data-phase="solid"] .species { --phase-color: var(--action); }
  .species:hover .name {
    color: var(--phase-color);
  }
  .species:hover,
  .species[aria-expanded="true"] {
    border-color: color-mix(in srgb, var(--phase-color) 55%, var(--edge));
    background: color-mix(in srgb, var(--phase-color) 11%, var(--surface-raised));
  }
  .species.locked { opacity: .62; border-color: color-mix(in srgb, var(--edge) 75%, transparent); cursor: pointer; filter: saturate(.55); }
  .species.depleted { opacity: .72; border-color: color-mix(in srgb, var(--warning) 38%, var(--edge)); cursor: pointer; }
  .species.locked:hover .name { color: var(--ink); }
  .lock { color: var(--dim); font-weight: 900; }
  .loan { padding: .12rem .28rem; border-radius: 6px; color: var(--instrument); background: color-mix(in srgb, var(--instrument) 11%, var(--surface)); font-size: .48rem; font-weight: 850; text-transform: uppercase; }
  /* Only the empty bottle stays on the row. A LEVEL is a quantity and
     belongs behind the (i) with the other numbers; an empty one changes
     what the next tap does, so it has to be visible without one. */
  .bottle.out { margin-left: auto; flex: none; padding: .12rem .3rem; border-radius: 6px; color: var(--warning); background: color-mix(in srgb, var(--warning) 13%, transparent); font-size: .54rem; font-weight: 800; line-height: 1.15; white-space: nowrap; }
  .stock-lock { hyphens: auto; overflow-wrap: anywhere; margin: 0 .2rem .5rem; padding: .5rem; border-left: 3px solid var(--instrument); border-radius: 7px; color: var(--dim); background: color-mix(in srgb, var(--instrument) 7%, transparent); font-size: .68rem; line-height: 1.35; }
  .depleted-note { border-left-color: var(--warning); background: color-mix(in srgb, var(--warning) 7%, transparent); }
  .name {
    /* `flex: 1` means a zero basis, so the name took whatever the rest of
       the line left it. For a mixture the registry writes out in full —
       "H2O + NaCl + CH3COOH" beside a lock badge — that was TWO pixels at
       320px: a row that said everything except the word the reader came
       for, and a `.name` narrower than one character of it. A floor makes
       the row wrap instead, which is what `flex-wrap` on it is for: the
       name keeps a readable column and the formula moves underneath.
       Measured on the built payload — the narrowest name on a 320px
       cabinet goes from 2px to 70px, and no page gains a scrollbar.

       "Wasserstoffperoxid" is still wider than the 240px pane it lives in.
       The document carries `lang` (i18n.svelte.ts sets it on every locale
       change), so `hyphens: auto` can break the compound where German
       allows; `overflow-wrap: anywhere` is the fallback for the names no
       hyphenation dictionary knows. */
    flex: 1 1 8ch;
    min-width: 8ch;
    hyphens: auto;
    overflow-wrap: anywhere;
  }
  .formula {
    color: var(--dim);
  }
  .amounts {
    /* At most two rows at every width this pane is ever given, and the
       wrapping does the deciding rather than a media query.
       - Where there is room (a phone's full-width cabinet, ~296px) the
         stepper, the unit and "add" share row one and only the capacity
         hint wraps under them.
       - At the 207px the desktop cabinet gives this form, "add" wraps too
         and the hint sits beside it. Still two rows.
       What it replaced was six: one control per row, each under its own
       caption, plus a sentence about the vessel's capacity. */
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.3rem;
    padding: 0.5rem 0.2rem;
  }
  .stepper {
    /* 88px of touch targets plus a number wide enough to read. Below this
       the number field was measured at 33px — too narrow to edit in.

       GUI-123: the two buttons are **px, not rem**, and the difference is
       a defect the legibility sweep caught the day it learned to read
       form controls. A touch target is a PHYSICAL size — 44 px is what a
       finger hits — and it does not grow because the reader asked for
       bigger text. At `2.75rem` they did: at a 32 px root they became
       88 px each, took 176 of the stepper's 262 px, and left the number
       field 86.4 px, in which its own value "100" no longer fit. The
       reader had asked for larger type and been given a field they could
       not read their own number in.

       px is also what every other target in this app uses — the register
       dial's 40, the dock's 36, the pane heading's 44 — so this was the
       outlier rather than the convention. Page zoom still scales these,
       because page zoom scales px; only TEXT zoom does not, which is
       exactly the distinction that was lost. */
    flex: 1 1 8.5rem;
    /* 88px of button plus the field's own 4rem floor. In rem because the
       half that has to scale is the field: at a 32px root this is 304px
       and the field gets 216 of it, which is what the reader asked for by
       enlarging their type. */
    min-width: 9.5rem;
    display: grid;
    grid-template-columns: 44px minmax(0, 1fr) 44px;
  }
  .amounts select {
    flex: 0 1 auto;
    min-width: 3.6rem;
  }
  .add-amount {
    flex: 1 1 4.6rem;
    min-width: 4.6rem;
  }
  .stepper input {
    border-radius: 0;
    text-align: center;
    /* GUI-123. The floor is in **rem**, and that is the other half of the
       ruling: the buttons beside it are px because a finger is physical,
       and this is rem because it holds TYPE. A field's minimum has to
       grow with the text in it for the same reason a target's must not.

       `.amounts input` sets `min-width: 0` so the row can wrap, which for
       this one field is a licence to be squeezed to nothing — CI measured
       it at **51.7 px inside a 139.7 px stepper**, with "100" no longer
       fitting. 4rem is the value plus its padding with room to edit. */
    min-width: 4rem;
    /* The native spin buttons are redundant beside the − and + this
       stepper already has, and they eat 13-17 px of a field that has none
       to spare. Removing them is most of what the floor above is buying. */
    appearance: textfield;
    -moz-appearance: textfield;
  }
  .stepper input::-webkit-outer-spin-button,
  .stepper input::-webkit-inner-spin-button {
    appearance: none;
    margin: 0;
  }
  .step {
    /* 44px is the smallest target a finger hits reliably; the measured
       height here was 38. In px rather than rem since GUI-123, for the
       reason the `.stepper` grid above gives: a finger is the same size
       whatever type the reader has chosen. */
    min-height: 44px;
    min-width: 44px;
    background: var(--panel-raised);
    border: 1px solid var(--edge);
    color: var(--ink);
    font-size: 1.05rem;
    line-height: 1;
    cursor: pointer;
  }
  .step:first-child {
    border-radius: 9px 0 0 9px;
  }
  .step:last-child {
    border-radius: 0 9px 9px 0;
  }
  .step:hover {
    background: var(--panel);
  }
  .amounts input,
  .amounts select,
  .add-amount {
    background: var(--panel-raised);
    border: 1px solid var(--edge);
    border-radius: 9px;
    color: var(--ink);
    font: inherit;
    font-size: 0.8rem;
    padding: 0.38rem 0.45rem;
    min-width: 0;
    /* 44px, not the 38px this used to say: measured on the bench at iPad
       size, 38 is under the touch minimum and this whole row is meant to
       be tapped. In px rather than rem since GUI-123, for the reason the
       `.stepper` grid gives: a finger is the same size whatever type the
       reader has chosen. */
    min-height: 44px;
  }
  .add-amount { color: var(--on-accent); background: var(--action); border-color: var(--action); cursor: pointer; font-weight: 750; }
  .amounts small { flex: 1 1 6.5rem; min-width: 6rem; color: var(--dim); font-size: 0.6rem; line-height: 1.2; }
</style>
