<script lang="ts">
  import { tick, type Snippet } from "svelte";
  import { typesetFormulaTokens } from "../formula";
  import type { ShelfItem } from "../session.svelte";
  import { amountUnits, suggestedReagentDose, type AmountUnit } from "../amounts";
  import {
    SOLUTION_UNITS,
    concentrationOptions,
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
    cabinetActions,
    cabinetFilter,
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
    cabinetActions?: Snippet;
    cabinetFilter?: Snippet;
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
  // Placeholders only: the reagent's suggested dose is applied when opened.
  let amountValue = $state(0.1);
  let amountUnit = $state<AmountUnit>("mol");
  // E1: "" is the pure compound; "custom" reveals a typed field.
  let concentration = $state("");
  let customConcentration = $state("");
  function chosenConcentration(): string {
    return concentration === "custom" ? customConcentration : concentration;
  }
  function doseUnits(item: ShelfItem, token: string): readonly AmountUnit[] {
    return token || item.stock ? SOLUTION_UNITS : amountUnits(register, item.phase);
  }

  function openDose(item: ShelfItem) {
    open = item.key;
    const suggested = suggestedReagentDose(item, targetCapacityMl, register);
    amountValue = suggested.value;
    amountUnit = suggested.unit;
    concentration = suggested.concentration;
    customConcentration = "";
  }

  function chooseConcentration(item: ShelfItem, token: string) {
    const previous = suggestedReagentDose(item, targetCapacityMl, register, concentration);
    const isSuggested = amountValue === previous.value && amountUnit === previous.unit;
    concentration = token;
    if (isSuggested || !doseUnits(item, token).includes(amountUnit)) {
      const suggested = suggestedReagentDose(item, targetCapacityMl, register, token);
      amountValue = suggested.value;
      amountUnit = suggested.unit;
    }
  }

  /** The filter values keep the engine IDs, independent of display language. */
  let phase = $state("");
  let filtersOpen = $state(false);
  const phases = $derived(
    [...new Set(visible.map((s) => s.phase))].sort((a, b) =>
      t(a).localeCompare(t(b), i18n.locale),
    ),
  );
  $effect(() => {
    if (phase && !phases.includes(phase)) phase = "";
  });

  /**
   * GUI-093: the chemistry axis beside the phase one. Roles are derived
   * from engine data (see reagentRoles.ts) over the whole catalogue, so a
   * material can be classified by the components it names. The filter
   * offers the roles available in the current cabinet scope.
   */
  let role = $state<ReagentRole | "">("");
  const roleIndex = $derived(deriveShelfRoles(items));
  const rolesOf = (key: string): readonly ReagentRole[] => roleIndex.get(key) ?? [];
  const roles = $derived(
    REAGENT_ROLES.filter((candidate) =>
      // i18n-ok: `candidate` is a role key, not a rendered string, and the
      // options keep REAGENT_ROLES' pedagogical order in every language
      // rather than re-sorting acid/base/salt alphabetically per locale.
      visible.some((item) => rolesOf(item.key).includes(candidate)),
    ),
  );
  $effect(() => {
    if (role && !roles.includes(role)) role = "";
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
   * filterable by one. The filters answer "show me only the acids"; the
   * headings answer the question a learner asks before they know what to
   * ask for, which is "what kinds of thing are on this shelf".
   *
   * One heading per bottle, not several. A species can hold more than one
   * role — citric acid is an acid and an organic — and filing it under
   * both would make the shelf longer than the cabinet and the tally below
   * it a lie. The first role in `REAGENT_ROLES` order is the primary one,
   * and that order is pedagogical rather than alphabetical (see
   * `reagentRoles.ts`), so a substance lands under the most useful thing
   * it is. The other roles are not lost: the filters still find it, and the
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
   * narrowed to one role already carries its heading in the filter,
   * and a shelf with a single group would spend a whole row saying what
   * every bottle underneath it already says.
   */
  const grouping = $derived(!role && grouped.length > 1);
  const hasFilters = $derived(phases.length > 1 || roles.length > 1 || (mode === "story" && cabinetFilter !== undefined));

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
  const hazardLabels = (item: ShelfItem) => [...new Set(item.hazards ?? [])];
  const hazardLine = (item: ShelfItem) => [
    ...hazardLabels(item).map((label) => t(label).replaceAll("_", " ")),
    item.hazard_assessed === false ? t("hazards unassessed") : "",
  ].filter(Boolean).join(" · ");

  function hazardMeaning(label: string): string {
    switch (label) {
      // OSHA Hazard Communication, Appendix B (physical hazards).
      case "oxidiser": return t("Oxidisers can make other materials catch fire more easily or burn more intensely.");
      case "reducing_agent": return t("A reducing agent donates electrons and can react strongly with an oxidiser.");
      case "flammable":
      case "flammable_solid": return t("This material can catch fire and burn.");
      case "water_reactive": return t("Contact with water can cause a hazardous reaction.");
      case "corrosive": return t("A corrosive material can damage skin or eyes on contact.");
      case "irritant": return t("An irritant can inflame skin, eyes or airways.");
      case "toxic": return t("Exposure to this material can harm health.");
      case "carcinogen": return t("Exposure can increase the risk of cancer.");
      case "cryogen": return t("This very cold material can cause cold burns.");
      case "asphyxiant": return t("It can make the surrounding air unsafe to breathe by reducing available oxygen.");
      default: return t("The lab registry flags this material for safety review.");
    }
  }

  function phaseMeaning(phase: string): string | undefined {
    switch (phase) {
      case "aqueous": return t("Aqueous means dissolved in water.");
      case "liquid": return t("A liquid flows and takes the shape of its container.");
      case "solid": return t("A solid holds its shape. A powder or crystals can be solid too.");
      case "gas": return t("A gas expands to fill the space available to it.");
    }
  }

  function speciesRows(item: ShelfItem): InfoRow[] {
    const rows: InfoRow[] = [{ term: t("physical state"), detail: t(item.phase) }];
    if (item.appearance && item.appearance !== item.material_details?.preparation) {
      rows.push({ term: t("visual appearance"), detail: t(item.appearance) });
    }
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
    const labels = hazardLabels(item);
    const unassessed = item.hazard_assessed !== true;
    rows.push({
      term: t("safety labels"),
      detail: unassessed ? t("hazards unassessed") : labels.length ? "" : t("no safety labels recorded"),
      tone: unassessed && !labels.length ? "warn" : labels.length ? "danger" : undefined,
      explanations: labels.map((label) => ({ label: t(label).replaceAll("_", " "), text: hazardMeaning(label) })),
    });
    const badge = stockBadge(bottles[item.key], t);
    if (badge) rows.push({ term: t("in the bottle"), detail: badge });
    const itemAccess = access_(item.key);
    if (mode === "story" && itemAccess.available && !itemAccess.loaned) {
      rows.push({ term: t("shelf stock"), detail: stockLabel(stockRemaining(item, stockUsed)) });
    }
    return rows;
  }

  function moreSpeciesRows(item: ShelfItem): InfoRow[] {
    const rows: InfoRow[] = [];
    const phaseDetails = phaseMeaning(item.phase);
    if (phaseDetails) rows.push({ term: t("physical state"), detail: phaseDetails, block: true });
    if (typeof item.charge === "number") rows.push({ term: t("charge"), detail: item.charge > 0 ? `+${item.charge}` : String(item.charge) });
    if (typeof item.density === "number" && item.density > 0) rows.push({
      term: t("density"),
      detail: `${item.density.toLocaleString(i18n.locale, { maximumSignificantDigits: 5 })} g/mL`,
    });
    if (item.flame) rows.push({ term: t("flame test colour"), detail: t(item.flame) });
    if (item.stock) rows.push({ term: t("concentration"), detail: item.stock.label });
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
    if (!recipe && item.components?.length) rows.push({
      term: t("ingredients"),
      detail: item.components.map((key) => t(items.find((candidate) => candidate.key === key)?.name ?? key.replaceAll("_", " "))).join(" · "),
      block: true,
    });
    if (!recipe && item.provenance) rows.push({ term: t("provenance"), detail: item.provenance, block: true });
    return rows;
  }

  function toggle(item: ShelfItem) {
    if (open === item.key) {
      open = null;
      return;
    }
    openDose(item);
  }

  let handledFocus = -1;
  let amountForm: HTMLFormElement | undefined = $state();
  $effect(() => {
    if (!focusRequest || focusRequest.nonce === handledFocus) return;
    const item = items.find((candidate) => candidate.key === focusRequest.key);
    if (!item) return;
    handledFocus = focusRequest.nonce;
    query = t(item.name);
    phase = "";
    role = "";
    filtersOpen = false;
    openDose(item);
    void tick().then(() => amountForm?.querySelector("input")?.focus());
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
  {#if cabinetActions || hasFilters}
    <div class="shelf-toolbar">
      {@render cabinetActions?.()}
      {#if hasFilters}
        <!-- Escape from either selector closes the shared disclosure. -->
        <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
        <details class="shelf-filters" bind:open={filtersOpen}
          onfocusout={(event) => {
            if (event.relatedTarget instanceof Node && !event.currentTarget.contains(event.relatedTarget)) filtersOpen = false;
          }}
          onkeydown={(event) => {
            if (event.key === "Escape" && filtersOpen) {
              event.stopPropagation();
              filtersOpen = false;
              event.currentTarget.querySelector("summary")?.focus();
            }
          }}>
          <summary>{t("filters")}{#if phase || role}<span class="filter-count">{Number(Boolean(phase)) + Number(Boolean(role))}</span>{/if}</summary>
          <div class="filter-fields">
            {#if mode === "story"}{@render cabinetFilter?.()}{/if}
            {#if phases.length > 1}
              <label>
                {t("phase filter")}
                <select data-filter="phase" bind:value={phase}>
                  <option value="">{t("all phases")}</option>
                  {#each phases as p (p)}<option value={p}>{t(p)}</option>{/each}
                </select>
              </label>
            {/if}
            {#if roles.length > 1}
              <label>
                {t("role filter")}
                <select data-filter="role" bind:value={role}>
                  <option value="">{t("all families")}</option>
                  {#each roles as r (r)}<option value={r}>{t(ROLE_LABELS[r])}</option>{/each}
                </select>
              </label>
            {/if}
          </div>
        </details>
      {/if}
    </div>
  {/if}
  <input
    type="search"
    placeholder={t("find a substance…")}
    aria-label={t("find a substance")}
    onfocus={() => (filtersOpen = false)}
    bind:value={query}
  />
  <!-- One bottle. Rendered from two places — under a role heading and
       in the flat list — so the row itself can have exactly one
       definition. Duplicating ninety lines of markup to add headings is
       how the two copies drift. -->
  {#snippet shelfRow(item: ShelfItem)}
  {@const access = access_(item.key)}
  {@const hazardMark = item.hazards?.length ? "warning" : item.hazard_assessed === false ? "unknown" : undefined}
  {@const remaining = mode === "story" ? stockRemaining(item, stockUsed) : Number.POSITIVE_INFINITY}
  {@const bottle = bottles[item.key]}
  {@const emptyBottle = isExhausted(bottle)}
  <!-- An engine-empty bottle is depleted whatever the mode says: a
       mission kit cannot loan what the ledger no longer holds. -->
  {@const depleted = emptyBottle || (access.available && !access.loaned && remaining === 0)}
  {@const usable = access.available && !depleted}
  <li data-phase={item.phase} data-role={primaryRole(item.key)}>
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
        <SpeciesChip {item} showHazard={false} />
        <span class="name" title={t(item.name)}>{t(item.name)}</span>
        <span class="species-meta" class:with-status={access.loaned || depleted || !access.available}>
          <span class="formula" title={typesetFormulaTokens(item.formula)}>{typesetFormulaTokens(item.formula)}</span>
          {#if access.loaned && !depleted}<span class="stock-state loan">{t("mission kit")}</span>{/if}
          {#if depleted}<span class="stock-state out">{t("empty")}</span>{/if}
          {#if !access.available && !depleted}<span class="stock-state lock" title={lockNote(access, t, cabinet)}>⌁</span>{/if}
        </span>
      </button>
      <InfoToggle
        expanded={info === item.key}
        controls={infoPanelId(item.key)}
        label={[t("about {name}", { name: t(item.name) }), hazardLine(item)].filter(Boolean).join(" · ")}
        indicator={hazardMark}
        onclick={() => (info = info === item.key ? null : item.key)}
      />
    </div>
    {#if info === item.key}
      {@const moreRows = moreSpeciesRows(item)}
      <section class="substance-info" id={infoPanelId(item.key)} aria-label={t("about {name}", { name: t(item.name) })}>
        <header><strong>{t(item.name)}</strong> <span>{typesetFormulaTokens(item.formula)}</span></header>
        <InfoPanel id={`${infoPanelId(item.key)}-facts`} rows={speciesRows(item)} />
        {#if moreRows.length > 0}
          <details class="substance-more">
            <summary>{t("more about this substance")}</summary>
            <InfoPanel id={`${infoPanelId(item.key)}-more`} rows={moreRows} />
          </details>
        {/if}
      </section>
    {/if}
    {#if open === item.key}
      {#if usable}
        <form
          bind:this={amountForm}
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
            {#each doseUnits(item, concentration) as unit (unit)}
              <option value={unit}>{unit}</option>
            {/each}
          </select>
          {#if concentrationOptions(register, item.key).length}
            <select aria-label={t("concentration")} value={concentration}
              onchange={(event) => chooseConcentration(item, event.currentTarget.value)}>
              {#each concentrationOptions(register, item.key) as option (option.token)}
                <option value={option.token}>{option.token.replace(/([M%])$/, " $1") || t("pure substance")}</option>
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
          <small title={t("selected vessel capacity: {capacity} mL", { capacity: targetCapacityMl })}>
            {item.stock ? `${item.stock.label} · ` : ""}{t("vessel: {capacity} mL", { capacity: targetCapacityMl })}
          </small>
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
  .shelf-toolbar {
    position: relative;
    z-index: 3;
    display: flex;
    align-items: stretch;
    justify-content: space-between;
    gap: .25rem;
    flex: none;
    margin: .35rem .55rem 0;
  }
  .shelf-filters { flex: none; }
  .shelf-filters summary {
    height: 100%;
    min-height: 36px;
    display: flex;
    align-items: center;
    gap: .24rem;
    padding: .18rem .38rem;
    border: 1px solid var(--edge);
    border-radius: 8px;
    background: var(--surface-raised);
    color: var(--ink);
    font-size: .72rem;
    cursor: pointer;
    list-style: none;
  }
  .shelf-filters summary::-webkit-details-marker { display: none; }
  .shelf-filters summary::after { content: "⌄"; }
  .shelf-filters[open] summary { border-color: var(--primary); }
  .filter-count { color: var(--primary); font-weight: 800; }
  .filter-fields {
    position: absolute;
    inset-inline: 0;
    top: calc(100% + .25rem);
    display: grid;
    gap: .4rem;
    padding: .45rem;
    border: 1px solid var(--edge);
    border-radius: 9px;
    background: var(--surface);
    box-shadow: 0 8px 20px var(--overlay-shadow);
  }
  .filter-fields :global(label) { display: grid; gap: .15rem; color: var(--dim); font-size: .7rem; }
  .filter-fields :global(select) { width: 100%; min-height: 34px; font: inherit; }
  .shelf-filters:not([open]) .filter-fields { display: none; }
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
    flex: none;
    margin: .35rem .55rem;
    background: var(--panel-raised);
    border: 1px solid var(--edge);
    border-radius: 8px;
    color: var(--ink);
    font: inherit;
    font-size: .8rem;
    padding: .25rem .5rem;
    min-height: 36px;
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
     the one element that owns every group: the list stays the flexible part of the shelf. The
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
  .group[aria-labelledby$="unsorted"] .group-head { font-style: italic; }
  .row {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto;
    gap: .25rem;
    margin-bottom: .2rem;
  }
  .species {
    --phase-color: var(--primary);
    display: grid;
    grid-template-columns: 19px minmax(0, 1.35fr) minmax(0, 1fr);
    align-items: center;
    gap: .3rem;
    min-width: 0;
    min-height: 40px;
    padding: .21rem .36rem;
    border: 1px solid color-mix(in srgb, var(--phase-color) 13%, transparent);
    border-inline-start: 3px solid color-mix(in srgb, var(--phase-color) 72%, var(--edge));
    border-radius: 8px;
    background: color-mix(in srgb, var(--phase-color) 5%, var(--surface-raised));
    color: var(--ink);
    font: inherit;
    font-size: .78rem;
    line-height: 1.16;
    text-align: start;
    cursor: pointer;
  }
  .species > :global(.chip) { width: 19px; height: 19px; }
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
  .stock-state { display: block; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-size: .58rem; font-weight: 750; }
  .loan { color: var(--instrument); }
  .out { color: var(--warning); }
  .lock { color: var(--dim); }
  .stock-lock { hyphens: auto; overflow-wrap: anywhere; margin: 0 .2rem .5rem; padding: .5rem; border-left: 3px solid var(--instrument); border-radius: 7px; color: var(--dim); background: color-mix(in srgb, var(--instrument) 7%, transparent); font-size: .68rem; line-height: 1.35; }
  .depleted-note { border-left-color: var(--warning); background: color-mix(in srgb, var(--warning) 7%, transparent); }
  .name, .formula {
    min-width: 0;
    display: -webkit-box;
    -webkit-box-orient: vertical;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    overflow: hidden;
    overflow-wrap: anywhere;
  }
  .name { hyphens: auto; }
  .species-meta { min-width: 0; text-align: end; }
  .formula { color: var(--dim); font-size: .76rem; }
  .with-status .formula { -webkit-line-clamp: 1; line-clamp: 1; }
  .substance-info { margin: 0 0 .4rem; overflow-wrap: anywhere; }
  .substance-info header { display: flex; flex-wrap: wrap; gap: .15rem .4rem; padding: .25rem .4rem; font-size: .73rem; }
  .substance-info header span { color: var(--dim); }
  .substance-more { font-size: .7rem; }
  .substance-more summary { margin-inline: .35rem; padding: .22rem 0; color: var(--primary); cursor: pointer; }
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
