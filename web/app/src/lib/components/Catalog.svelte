<!--
  ONE catalogue. One card. One row of filters.

  There used to be two catalogues in two components; then there was one
  component still drawing two tiers, and a tier is exactly the thing a
  learner cannot filter by, cannot search across, and did not ask for. The
  two shapes disagreed about everything a card is: one was a row with an
  equation, the other a wide card with a phenomenon; one had status chips
  and a topic menu, the other concept and curriculum tabs and a completion
  filter; and the second tier wore a name that told a reader it was for
  younger children, which is a judgement about the READER made by the file
  the content happened to ship in.

  So the tiers are gone. `lib/catalogEntry.ts` maps both corpora into one
  view model — preserving authored learning progress, curriculum-placement
  metadata, duration and topics that only one side carried — and everything
  below draws exactly one kind
  of card from it. What used to be the tier is now the LEVEL chip, which is
  a claim about the experiment rather than about the person reading it, and
  which composes with every other filter instead of partitioning the
  library before they are applied.

  The filters are one horizontally scrolling rail (the shelf's pattern),
  because two rows of chips on a phone pushed the experiments themselves
  below the fold: the filter must never be taller than the thing it
  filters. The concept and curriculum doors became two selects in that same
  rail — the same browsing, minus a mode switch that hid the cards.

  Every card offers the same primary action, and which action it is follows
  the CONTENT: an entry with a script runs on the visible bench, one whose
  procedure was written as a guided lesson opens that lesson. Both go
  through `runCatalogEntry`, one step at a time, on the bench you can see.

  GUI-105 folded in the third population. The five hundred reviewed corpus
  questions used to live behind their OWN dialog, so "can this bench do
  X?" had to be asked in two places or it got a wrong "no" — an author's
  distinction (runnable experiment vs. reviewed answer) standing in a
  reader's way. They are now rows of this same index, searched by the same
  predicate, with the kind as a badge and a facet chip.

  What is deliberately NOT flattened is the claim. A question is not an
  experiment: sixty of them are refusals that ship no script at all, so
  the counts stay separate and separately labelled, the run affordance
  follows script presence rather than kind, and a question row draws no
  readiness line, no completion chip and no materials list, because it
  makes none of those claims.
-->
<script lang="ts">
  import { untrack } from "svelte";
  import {
    conceptIndex,
    relatedConcepts,
    scriptKit,
    type CheckResult,
    type CodexEntry,
    type CodexModel,
  } from "../codex";
  import type { Session } from "../session.svelte";
  import KitStrip from "./KitStrip.svelte";
  import GuidedLessons from "./GuidedLessons.svelte";
  import { missionTitle, type MissionSummary } from "../storyProgress";
  import ComparisonResults from "./ComparisonResults.svelte";
  import { comparisonRows, type ComparisonRow } from "../comparisonResults";
  import { t, tSlug, tEngine, i18n } from "../i18n.svelte";
  import { expectationLabel } from "../expectationLabel";
  import { shelfAccess } from "../catalogProgress";
  import { equipmentById } from "../equipmentCatalogue";
  import type { CatalogItem } from "../host/EngineHost";
  import {
    CATALOG_DURATIONS,
    CATALOG_LEVELS,
    CATALOG_SOURCES,
    authoredRelatedEntries,
    durationLabel,
    experimentOnlyFilters,
    filterCatalogEntries,
    levelCounts,
    levelLabel,
    NO_CATALOG_FILTERS,
    oneIndex,
    presentPlacements,
    presentTopics,
    runTargetLabel,
    slugWords,
    sourceCounts,
    sourceLabel,
    sourceLabelPlural,
    topicLabel,
    type CatalogEntry,
    type CatalogFilters,
    type CatalogLevel,
    type CatalogSourceKind,
  } from "../catalogEntry";
  import {
    CATALOG_ESTIMATE,
    CATALOG_FIRST_DRAW,
    catalogWindow,
    estimateRowHeight,
    rowCountFor,
    rowTops,
  } from "../catalogWindow";
  import { localiseCapability, type CapabilityPrompt } from "../capabilities";
  import {
    canUseFreshVessels,
    loadRunMode,
    runCatalogEntry,
    runGate,
    runnableLines,
    saveRunMode,
    scriptForDecision,
    type BenchDecision,
    type RunMode,
    type RunStep,
    type StepReport,
    type StepVerdict,
  } from "../catalogRunner";
  import {
    codexLearningLabel,
    guidedLearningLabel,
    kidsConnections,
    type KidsExperiment,
  } from "../kidsCatalog";
  import { NO_STEP_PROSE, sayForScript, type StepProseIndex } from "../stepProse";

  let {
    entries,
    models = [],
    kidsEntries = [],
    prompts = [],
    stepProse = NO_STEP_PROSE,
    session,
    capabilityIds = new Set<string>(),
    codexIds = new Set<string>(),
    initial = null,
    kidsInitial = null,
    initialLevel = null,
    initialSource = null,
    initialQuestion = null,
    guidedOpen = $bindable(false),
    missions,
    caseBriefed,
    oncasebriefed,
    onabandonlesson,
    onlesson,
    onquest,
    onsandbox,
    onclose,
  }: {
    entries: CodexEntry[];
    models?: CodexModel[];
    kidsEntries?: KidsExperiment[];
    /** The reviewed corpus questions — the index's third population. */
    prompts?: CapabilityPrompt[];
    /** One sentence per script line, for the learner who paces a run. */
    stepProse?: StepProseIndex;
    session: Session;
    capabilityIds?: ReadonlySet<string>;
    codexIds?: ReadonlySet<string>;
    /** Open directly on one entry (the concept map hands entries over). */
    initial?: CodexEntry | null;
    /** Open on one entry by its guided-task id — the concept map's other
     * hand-over. It seeds the shared search rather than pinning it, so the
     * learner can widen it immediately. */
    kidsInitial?: string | null;
    /** A door that used to open a tier now opens the list pre-filtered. */
    initialLevel?: CatalogLevel | null;
    /** The old capability dialog is now this list, pre-filtered to questions. */
    initialSource?: CatalogSourceKind | null;
    /** Open on one corpus question by id — the same hand-over `initial`
     * makes for a codex entry, now that a question is a row of this same
     * index and has a page of its own here. */
    initialQuestion?: string | null;
    guidedOpen?: boolean;
    missions: MissionSummary[];
    caseBriefed: boolean;
    oncasebriefed: () => void;
    onabandonlesson: () => void;
    onlesson?: (file: string) => void;
    onquest?: (id: string) => void;
    onsandbox?: (entry: KidsExperiment) => void;
    onclose: () => void;
  } = $props();

  const activeMission = $derived(session.lesson?.lesson.name ?? null);

  /** Materials the learner can actually reach right now.
   *
   * Through `shelfAccess`, because "reach" is a question about the mode
   * before it is one about the catalog: in Sandbox every material is on
   * the shelf, and asking availability alone answered that an unanswered
   * catalog means an empty shelf — so every entry here read as needing
   * materials the learner already had. */
  const shelfKeys = $derived(new Set(
    session.shelf
      .filter((item) => shelfAccess(session.catalog, item.key, session.labMode).available)
      .map((item) => item.key),
  ));

  /**
   * Both corpora as one list.
   *
   * Rebuilt when the locale changes, because the titles and the one-line
   * hooks ARE the search index: a reader typing German has to match the
   * German they can see, which is the defect `catalogSearch` was written
   * for and which a cached English index would quietly bring back.
   */
  const all = $derived(oneIndex(entries, kidsEntries, prompts, {
    locale: i18n.locale,
    translate: t,
    completed: session.completedExperiments,
    completedMissions: session.completedMissions,
    shelfKeys,
    catalog: session.catalog,
  }));
  const byId = $derived(new Map(all.map((entry) => [entry.id, entry])));

  let filters = $state<CatalogFilters>({
    ...NO_CATALOG_FILTERS,
    level: untrack(() => initialLevel),
    source: untrack(() => initialSource),
    query: untrack(() => kidsInitial ?? ""),
  });
  const shown = $derived(filterCatalogEntries(all, filters));
  const counts = $derived(levelCounts(all));
  /**
   * The headline, derived rather than typed.
   *
   * Three populations, counted from the rows themselves and labelled
   * separately, because "752 experiments" would be a bigger number and a
   * false one: sixty of the questions have no script and one has no
   * science yet. #505 is the standing lesson — `models.toml` reported
   * 100% German over 325 English strings — so a total nobody derives is a
   * total nobody can trust.
   */
  const kinds = $derived(sourceCounts(all));
  const experimentTotal = $derived(kinds.codex + kinds.guided);
  const topics = $derived(presentTopics(all)
    .map((topic) => ({ topic, label: t(topicLabel(topic)) }))
    .sort((a, b) => a.label.localeCompare(b.label, i18n.locale)));
  const concepts = $derived(conceptIndex(entries));
  const placements = $derived(presentPlacements(all, i18n.locale));
  const related = $derived(filters.concept ? relatedConcepts(entries, filters.concept).slice(0, 6) : []);

  /* ── Only what is on screen is in the DOM ───────────────────────────
     Seven hundred and thirty cards (230 experiments, 500 answered
     questions) is twelve thousand elements in one dialog, and every one
     of them is built, styled and laid out before the reader sees the
     dozen that fit. The arithmetic lives in `catalogWindow.ts`, pure, so
     the suite — which has no DOM — can hold it to account; everything
     here is measurement and plumbing.

     Losing find-in-page is the price, and it is not a price: the in-app
     box greps the DESCRIPTIONS as well as the titles, in the reader's
     language and in the canonical English underneath, which is more than
     Ctrl-F could reach even when every card was painted.
     `catalogEntry.test.ts` pins that haystack; this is only safe while it
     passes. */
  let panelEl = $state<HTMLElement | null>(null);
  let cardsEl = $state<HTMLElement | null>(null);

  /**
   * GUI-130: while a run is in progress, the bench pane reserves the
   * caption's height at its foot.
   *
   * GUI-126 capped the caption so it could not be a lid. It still SITS
   * over the bottom of the pane, and at 200% text zoom that is 49% of the
   * stage — measured, with the routing announcement already switched off,
   * so it is not the prose. It is the controls: a pressable "next step"
   * at a 32 px root is 190 px on its own, and no amount of trimming the
   * account gets a caption under that.
   *
   * So the answer is not a smaller caption, it is a REACHABLE bench. The
   * pane already scrolls (GUI-122); giving it bottom padding equal to the
   * caption means its content ends above the caption rather than under
   * it, and `scroll-padding-bottom` makes every `scrollIntoView` inside
   * it respect the same edge. That turns "half the stage is behind the
   * caption" into "all of the stage can be brought out from behind it",
   * which is the promise GUI-122 made about the pane's own foot.
   *
   * The height is measured rather than assumed: the caption is 201 px at
   * 1440x900 and 288 px at a 32 px root, and a constant would be wrong in
   * one of them. It rides on the document element because the pane is in
   * `App.svelte` and this is in the dialog — one custom property is a
   * smaller seam than a prop drilled through the layout.
   */
  $effect(() => {
    const root = typeof document === "undefined" ? null : document.documentElement;
    if (!root) return;
    if (!running || !panelEl) {
      root.removeAttribute("data-bench-run");
      root.style.removeProperty("--run-caption");
      return;
    }
    const panel = panelEl;
    const measure = () => {
      root.style.setProperty("--run-caption", `${Math.round(panel.getBoundingClientRect().height)}px`);
      // Re-align after the reserve changes, not only when the run
      // advances. A caption that grows — the reader zooms, or a step
      // writes more than the last one — moves the edge the glass was
      // aligned to, and nothing else would notice.
      alignVessel();
    };
    measure();
    root.setAttribute("data-bench-run", "");
    const observer = typeof ResizeObserver === "undefined" ? null : new ResizeObserver(measure);
    observer?.observe(panel);
    return () => {
      observer?.disconnect();
      root.removeAttribute("data-bench-run");
      root.style.removeProperty("--run-caption");
    };
  });

  /**
   * And the vessel is brought into the clear as each step lands.
   *
   * `block: "end"`, which with the pane's `scroll-padding-bottom` means
   * "align the bottom of the glass with the top of the caption". That is
   * the alignment the phenomena need: foam, bubbles, a precipitate and a
   * liquid line are all drawn in the BOTTOM of the vessel, and at 200%
   * text zoom the glass is 480 px inside a 371 px pane, so it cannot be
   * wholly clear at any scroll position and something has to choose which
   * half survives.
   *
   * `"nearest"` was tried first and was worse than doing nothing — 59% of
   * the glass covered against 21% — because for an element taller than
   * the scrollport it aligns the wrong edge.
   */
  function alignVessel(): void {
    if (typeof document === "undefined") return;
    const vessel = document.querySelector<HTMLElement>(".work-surface .vessel-position");
    if (!vessel) return;
    const still = typeof matchMedia === "function"
      && matchMedia("(prefers-reduced-motion: reduce)").matches;
    vessel.scrollIntoView({ block: "end", behavior: still ? "auto" : "smooth" });
  }

  $effect(() => {
    if (!running) return;
    // Read the step so this runs again when the run advances.
    void step?.index;
    alignVessel();
  });
  /** Resolved grid columns. Zero means "no layout has been read yet". */
  let columns = $state(0);
  let cardGap = $state(0);
  let scrollTop = $state(0);
  let viewportTop = $state(0);
  let viewportHeight = $state(0);
  /** Measured heights by grid-row index; re-measured whenever the list changes. */
  let rowHeights = $state<Map<number, number>>(new Map());
  /** The row holding keyboard focus, which is never windowed out. */
  let focusedRow = $state<number | null>(null);
  /**
   * The assumed height of a row nobody has looked at.
   *
   * Held still, and moved only when the measured mean has drifted by more
   * than a twentieth. Recomputing it on every measurement moved every
   * unmeasured row a pixel or two, which moved the anchor, which moved
   * the scroller, which produced another scroll event — the list
   * re-settling on every frame instead of once.
   */
  let rowEstimate = $state(CATALOG_ESTIMATE);

  const windowed = $derived(columns > 0
    ? catalogWindow({
        // The FILTERED length. Windowing the unfiltered index would put
        // the scrollbar and the drawn range on different lists.
        total: shown.length,
        columns,
        scrollTop,
        viewportTop,
        viewportHeight,
        heights: rowHeights,
        estimate: rowEstimate,
        gap: cardGap,
        pinned: focusedRow,
      })
    : null);

  /**
   * The rows to draw, in both modes.
   *
   * Before the first layout there is no column count to chunk by, so the
   * list is one ordinary grid of the first `CATALOG_FIRST_DRAW` cards —
   * cheap, correctly laid out by the same CSS, and replaced by the real
   * window on the next frame. Guessing the column count from the
   * breakpoints instead would put a copy of the CSS in here to drift.
   */
  const drawnRows = $derived(windowed
    ? windowed.rows.map((row) => ({ index: row.index, top: row.top, start: row.start, end: row.end }))
    : [{ index: 0, top: null as number | null, start: 0, end: Math.min(shown.length, CATALOG_FIRST_DRAW) }]);

  /** A new filter means new cards in every row, so every measurement is stale. */
  $effect(() => {
    shown;
    untrack(() => {
      if (rowHeights.size > 0) rowHeights = new Map();
    });
  });

  /**
   * Read the layout back, rather than recomputing it.
   *
   * The column count comes from the resolved `grid-template-columns` and
   * the gap from the resolved `column-gap`, so the breakpoints and the
   * track sizing stay in the stylesheet where they can be edited without
   * anyone remembering there is a copy in the script.
   */
  function measureCatalogWindow(readTracks = false): void {
    const panel = panelEl;
    const grid = cardsEl;
    if (!panel || !grid) return;
    const rows = [...grid.querySelectorAll<HTMLElement>(".cards-row")];
    if (rows.length === 0) return;

    const height = panel.clientHeight;
    if (height !== viewportHeight) viewportHeight = height;
    const top = grid.getBoundingClientRect().top - panel.getBoundingClientRect().top + panel.scrollTop;
    if (Math.abs(top - viewportTop) > 0.5) viewportTop = top;
    if (panel.scrollTop !== scrollTop) scrollTop = panel.scrollTop;

    /* `getComputedStyle` forces a style recalculation, and the track
       sizing can only change when something has been RESIZED. Reading it
       on every scroll frame cost more than the window saved. */
    if (readTracks || columns === 0) {
      const rowStyle = getComputedStyle(rows[0]!);
      const tracks = rowStyle.gridTemplateColumns
        .split(" ")
        .filter((track) => track !== "" && track !== "none").length;
      const gap = Number.parseFloat(rowStyle.columnGap);
      if (Number.isFinite(gap) && gap !== cardGap) cardGap = gap;
      // A different column count re-chunks the rows, so every height
      // cached against a row index now measures different cards.
      if (tracks > 0 && tracks !== columns) {
        columns = tracks;
        rowHeights = new Map();
        return;
      }
    }

    const next = new Map(rowHeights);
    let changed = false;
    for (const element of rows) {
      const index = Number(element.dataset.row);
      if (!Number.isInteger(index)) continue;
      const measured = element.getBoundingClientRect().height;
      if (measured > 0 && Math.abs((next.get(index) ?? -1) - measured) > 0.5) {
        next.set(index, measured);
        changed = true;
      }
    }
    if (!changed) return;

    const mean = estimateRowHeight(next);
    const settled = Math.abs(mean - rowEstimate) / rowEstimate > 0.05 ? mean : rowEstimate;

    /* Learning a real height moves every row below it, which would drag
       the content the reader is looking at out from under them. So the
       topmost row of the contiguous band is an anchor — not `rows[0]`,
       which may be the pinned focus row from somewhere else entirely —
       and whatever the measurement did to its offset is added straight
       back to the scroller. */
    const anchor = windowed?.rows.find((row) => row.index === windowed.first) ?? null;
    rowHeights = next;
    rowEstimate = settled;
    if (anchor && anchor.top > 0) {
      const after = rowTops(
        rowCountFor(shown.length, columns),
        next,
        settled,
        cardGap,
      ).tops[anchor.index];
      const drift = (after ?? anchor.top) - anchor.top;
      if (Math.abs(drift) > 0.5) {
        panel.scrollTop += drift;
        scrollTop = panel.scrollTop;
      }
    }
  }

  /** Re-measure after every render of the list. */
  $effect(() => {
    drawnRows;
    measureCatalogWindow();
  });

  /* And when the dialog changes size without the list changing.
     Only the PANEL is observed. The grid's own height is set from the
     window's total, so observing it would make every learnt row height
     re-enter the measurement that produced it. */
  $effect(() => {
    const panel = panelEl;
    if (!panel || typeof ResizeObserver === "undefined") return;
    const observer = new ResizeObserver(() => measureCatalogWindow(true));
    observer.observe(panel);
    return () => observer.disconnect();
  });

  let scrollScheduled = false;
  function onPanelScroll(): void {
    if (scrollScheduled || !panelEl) return;
    scrollScheduled = true;
    requestAnimationFrame(() => {
      scrollScheduled = false;
      if (panelEl) scrollTop = panelEl.scrollTop;
    });
  }

  /**
   * Which row holds focus, so the window never drops it.
   *
   * Removing the focused element sends focus to `<body>`, and the next
   * Tab then starts again from the top of the document — the reader
   * pressing Tab on a card lands in the browser chrome. Holding one extra
   * row in the DOM costs nothing and makes that impossible.
   */
  function onCardsFocusIn(event: FocusEvent): void {
    const target = event.target;
    const card = target instanceof Element ? target.closest("article[data-id]") : null;
    const id = card instanceof HTMLElement ? card.dataset.id : undefined;
    if (id === undefined || columns < 1) return;
    const index = shown.findIndex((entry) => entry.id === id);
    focusedRow = index < 0 ? null : Math.floor(index / columns);
  }

  function onCardsFocusOut(event: FocusEvent): void {
    const next = event.relatedTarget;
    if (!(next instanceof Node) || !cardsEl?.contains(next)) focusedRow = null;
  }

  /** Exact authored relations only: direct Codex ids, lesson ids, or capability ids. */
  function authoredRelated(entry: CatalogEntry): CatalogEntry[] {
    return authoredRelatedEntries(entry, all).slice(0, 4);
  }

  /**
   * What to CALL a catalog id on screen.
   *
   * The engine keys instruments `measure:<token>`, and `slugWords` leaves a
   * colon alone, so `t(slugWords(item.id))` handed the dictionary a wire tag
   * and the German build rendered "measure:ph". Ask the one equipment model
   * for its name first — every entry name has German — and only fall back to
   * the spaced slug, which is right for the reagent keys.
   */
  function accessName(item: CatalogItem): string {
    const entry = equipmentById(item.id);
    return entry ? t(entry.name) : t(slugWords(item.id));
  }

  function accessNote(item: CatalogItem): string | null {
    const reason = item.reason.reason;
    if (reason === "loaned") return t("loaned by the current mission");
    if (reason === "mission_only") return t("available only inside its mission");
    if (reason === "locked") {
      const remaining = Math.max(0, item.reason.minimum_completed - session.completedMissions.size);
      return remaining === 1
        ? t("complete one more mission to unlock")
        : t("complete {count} more missions to unlock", { count: remaining });
    }
    return null;
  }

  function modelText(model: CodexModel, field: "name" | "power"): string {
    const translated = model[`${field}_de` as "name_de" | "power_de"];
    return i18n.locale === "de" && translated ? translated : model[field];
  }

  function modelList(model: CodexModel, field: "explains" | "fails_at"): string[] {
    const translated = model[`${field}_de` as "explains_de" | "fails_at_de"];
    return i18n.locale === "de" && translated?.length === model[field].length ? translated : model[field];
  }

  /**
   * The open entry, held by id rather than by value.
   *
   * The list is rebuilt whenever the locale or the learner's progress
   * changes, so a captured object would go stale the moment either did —
   * the panel would keep showing the German title of an English session,
   * or a completion that has since been recorded.
   */
  let openId = $state<string | null>(untrack(() => initial?.id ?? initialQuestion ?? null));
  const open = $derived(openId === null ? null : byId.get(openId) ?? null);
  let tab = $state<"theory" | "procedure" | "run">("theory");
  let predicted = $state<number | null>(null);
  let result = $state<CheckResult | null>(null);
  let comparisons = $state<ComparisonRow[]>([]);
  let refusedLine = $state<string | null>(null);

  /** Linked learning, for the entries that name any. */
  const linksById = $derived(new Map(all
    .filter((entry) => entry.guided !== null)
    .map((entry) => [entry.id, kidsConnections(
      entry.guided!, capabilityIds, codexIds, session.completedMissions, session.completedExperiments,
    )])));

  /** Run state: the panel docks while these are live, so the stage shows. */
  let running = $state(false);
  let step = $state<RunStep | null>(null);
  let asking = $state(false);
  let decision = $state<BenchDecision | null>(null);
  let stopRequested = false;

  /**
   * Who says "next".
   *
   * Automatic is a demonstration; step by step is the experiment. A learner
   * who wants to watch one line land, read what it did, and only then let
   * the next one go had no way to ask for that — the run was a single
   * gesture whatever it contained. The choice is theirs, it is made before
   * the run rather than during it, and it is remembered, because a learner
   * who works this way works this way every time.
   */
  let runMode = $state<RunMode>(untrack(() => loadRunMode()));
  /** The step just finished, while the runner waits for an answer. */
  let stepReport = $state<StepReport | null>(null);
  let awaiting = $state(false);
  /**
   * Whether THIS run is a stepped one.
   *
   * Separate from `runMode` so the strip's buttons can stay mounted for
   * the whole run and merely go inert between steps. Unmounting them on
   * each answer would throw keyboard focus back to the body every time,
   * and "next step" is the one control a learner presses over and over.
   */
  let stepping = $state(false);
  /** True after a run the learner ended early: nothing was recorded. */
  let halted = $state(false);
  let answerStep: ((verdict: StepVerdict) => void) | null = null;

  function setRunMode(mode: RunMode) {
    runMode = mode;
    saveRunMode(mode);
  }

  /** Hand the runner the learner's answer, exactly once. */
  function answer(verdict: StepVerdict) {
    const resolve = answerStep;
    answerStep = null;
    awaiting = false;
    resolve?.(verdict);
  }

  /**
   * Stop, whichever mode is running.
   *
   * The automatic runner is polled between steps, so a flag reaches it;
   * a stepped one is parked on a promise, so it has to be answered. Doing
   * both is what makes one button honest in both modes.
   */
  function stopRun() {
    stopRequested = true;
    answer("stop");
  }

  /** Which question is on the bench right now, so its button can say so. */
  let questionRunning = $state<string | null>(null);

  /**
   * A reviewed question, run as itself — but gated like everything else.
   *
   * NOT through `runCatalogEntry`, for a reason that only shows up at its
   * last two lines: with no `expect` to check, `result.allOk` is true and
   * the runner MARKS THE ENTRY DONE. A corpus id would land in the
   * progress record as a completed experiment, which is the one claim
   * this whole task exists to refuse. (It would also have offered an
   * empty "predict & run" tab and an empty comparison table — a claim
   * that something was checked for the reader.)
   *
   * What the retired explorer did skip, and this does not, is the consent
   * gate. `session.runExperiment` writes line by line into the bench the
   * reader can SEE, so `add v1 water 100mL` landed in a vessel already
   * holding their work, silently. The gate's own pieces — `runGate`,
   * `canUseFreshVessels`, `scriptForDecision`, `session.clear()` — are
   * all plain functions over a script string, so a question asks the
   * same question an experiment does, with the same three answers.
   */
  function requestQuestionRun(entry: CatalogEntry) {
    if (!entry.prompt || questionRunning !== null || session.busy) return;
    if (entry.run.kind !== "question") return;
    if (runGate(session.scene, decision) === "ask") {
      asking = true;
      return;
    }
    void runQuestion(entry, decision);
  }

  async function runQuestion(entry: CatalogEntry, chosen: BenchDecision | null) {
    const prompt = entry.prompt;
    if (!prompt || questionRunning !== null) return;
    asking = false;
    decision = chosen;
    questionRunning = entry.id;
    try {
      if (chosen === "clear") await session.clear();
      await session.runExperiment(
        scriptForDecision(prompt.script.join("\n"), chosen, session.scene),
      );
      onclose();
    } finally {
      questionRunning = null;
      // Consent is per run, not per row: a replay of a question the
      // reader cleared the bench for has to ask again.
      decision = null;
    }
  }

  /** One press, routed to whichever runner the open row actually needs. */
  function proceed(chosen: BenchDecision | null) {
    if (open?.prompt) {
      void runQuestion(open, chosen);
      return;
    }
    void go(chosen);
  }

  function openEntry(entry: CatalogEntry, at: typeof tab = "theory") {
    openId = entry.id;
    tab = entry.script ? at : "theory";
    predicted = null;
    result = null;
    comparisons = [];
    refusedLine = null;
    asking = false;
    decision = null;
  }

  /** The card's primary action, which follows the content and not the corpus. */
  function act(entry: CatalogEntry) {
    switch (entry.run.kind) {
      case "script":
        openEntry(entry, "run");
        return;
      case "lesson":
        onlesson?.(entry.run.file);
        return;
      case "quest":
        onquest?.(entry.run.id);
        return;
      case "sandbox":
        if (entry.guided) onsandbox?.(entry.guided);
        return;
      default:
        // Every remaining kind — a question, an unanswered question, a
        // documented boundary — opens the entry page. The same shape the
        // codex path takes: the primary button names what the page will
        // offer, and the run itself is pressed there, with the script in
        // front of the reader rather than behind the press.
        openEntry(entry);
    }
  }

  function clearFilters() {
    filters = { ...NO_CATALOG_FILTERS };
  }

  /**
   * Filters no question can answer, named rather than left to look broken.
   *
   * A concept, a curriculum stage, a shelf and a readiness are properties
   * of an EXPERIMENT. A corpus question carries none of them, so any of
   * those filters drops all five hundred rows by construction — and a
   * reader who typed a question into one box and watched the answers
   * vanish gets the same wrong "no" the two doors used to give, only from
   * inside one of them. So the rail says which filter is doing it.
   */
  const questionsExcluded = $derived(
    kinds.capability > 0
    && filters.source !== "capability"
    && experimentOnlyFilters(filters)
    && shown.every((entry) => entry.source !== "capability"),
  );

  /** Keep the free text; drop only the axes a question cannot answer. */
  function showQuestionsInstead() {
    filters = {
      ...filters,
      source: "capability",
      concept: null,
      curriculum: null,
      shelfOnly: false,
      readiness: "all",
      progress: filters.progress === "completed" ? "all" : filters.progress,
    };
  }

  const filtering = $derived(
    filters.source !== null
    || filters.level !== null || filters.topic !== null || filters.duration !== null
    || filters.shelfOnly || filters.readiness !== "all" || filters.progress !== "all"
    || filters.concept !== null || filters.curriculum !== null || filters.query.trim() !== "",
  );

  // The register prose at the dial's level, tolerant of key spelling.
  const theory = $derived.by(() => {
    const script = open?.script;
    if (!script) return "";
    const r = script.registers ?? {};
    const lv = session.register;
    // German lives INSIDE the key here — `lv2_de` — because registers are
    // a map keyed by level, not a record of named fields. Every fallback
    // below keeps its German twin ahead of it, so a level translated but
    // not its neighbour still reads German at the level you asked for.
    const de = i18n.locale === "de";
    const pick = (k: string) => (de ? r[`${k}_de`] : undefined) ?? r[k];
    return (
      pick(lv) ??
      pick(lv.replace("lv", "")) ??
      pick("lv2") ??
      pick("2") ??
      Object.values(r)[0] ??
      ""
    );
  });
  /** One option in the reader's language.
   *
   * `options` is an array of plain strings, so it has no `_de` sibling to
   * read the way a named field does; the German is a parallel
   * `options_de` array. Positional, therefore, and the two must stay the
   * same length — a mismatch silently answers a different question than
   * the one the learner was shown, so a short array is treated as absent
   * rather than indexed into.
   */
  function optionText(
    p: { options?: string[]; options_de?: string[] } | null,
    i: number,
  ): string | undefined {
    if (!p || i18n.locale !== "de") return undefined;
    const de = p.options_de;
    if (!de || de.length !== (p.options?.length ?? -1)) return undefined;
    return de[i];
  }

  const prediction = $derived(open?.script?.expect?.predict ?? null);
  const mustPredict = $derived(prediction !== null && predicted === null);
  const stepCount = $derived(open?.script ? runnableLines(open.script.setup.script).length : 0);
  const canFresh = $derived(
    open?.script
      ? canUseFreshVessels(open.script.setup.script)
      : open?.prompt
        ? canUseFreshVessels(open.prompt.script.join("\n"))
        : false,
  );

  /**
   * What to watch for, line by line, in the language being read.
   *
   * Only the stepped run uses it: an automatic run is a demonstration
   * nobody is pacing, and a sentence that appears and is replaced every
   * 420 ms is noise rather than guidance.
   */
  const say = $derived(open?.script
    ? sayForScript(stepProse, open.script.id, open.script.setup.script, i18n.locale)
    : null);

  /** Ask before touching a bench that already has the learner's work on it. */
  function requestRun() {
    if (!open?.script || running || session.busy) return;
    if (runGate(session.scene, decision) === "ask") {
      asking = true;
      return;
    }
    void go(decision);
  }

  async function go(chosen: BenchDecision | null) {
    const script = open?.script;
    if (!script || running) return;
    asking = false;
    decision = chosen;
    running = true;
    result = null;
    comparisons = [];
    refusedLine = null;
    step = null;
    stepReport = null;
    halted = false;
    stepping = runMode === "step";
    stopRequested = false;
    try {
      const outcome = await runCatalogEntry(session, script, {
        decision: chosen,
        say: runMode === "step" ? (say ?? undefined) : undefined,
        onstep: (s) => {
          step = s;
          // The previous step's account belongs to the previous step.
          stepReport = null;
        },
        stopped: () => stopRequested,
        // Presence is the mode: handing the runner a gate is what makes it
        // wait, so an automatic run passes nothing rather than a flag the
        // runner would have to interpret.
        onstepdone: runMode === "step"
          ? (report) => new Promise<StepVerdict>((resolve) => {
              stepReport = report;
              awaiting = true;
              answerStep = resolve;
            })
          : undefined,
      });
      result = outcome.result;
      comparisons = outcome.walked
        ? comparisonRows(script.expect.assertions ?? [], outcome.snapshots, outcome.comparisonVessels, outcome.vesselOffset)
        : [];
      halted = outcome.halted;
      refusedLine = outcome.refusedAt === null ? null : (outcome.ran.at(-1) ?? null);
    } finally {
      running = false;
      step = null;
      stepReport = null;
      awaiting = false;
      stepping = false;
      answerStep = null;
      // Consent is per run, not per entry. A replay of an experiment the
      // learner cleared the bench for must ask again, or the second tap
      // is the silent wipe the first one was written to prevent.
      decision = null;
    }
  }

  const kitItems = $derived.by(() => {
    const script = open?.script;
    if (!script) return [];
    return scriptKit(script.setup.script)
      .map((k) => session.shelf.find((s) => s.key === k))
      .filter((s): s is NonNullable<typeof s> => s != null);
  });

  const diagnosisForPick = $derived.by(() => {
    if (!prediction || predicted === null || predicted === prediction.answer) return null;
    return prediction.diagnosis?.find((d) => d.option === predicted) ?? null;
  });

  /** Slugs as a card says them, in the reader's language. */
  const words = (values: readonly string[]) =>
    values.map((value) => t(slugWords(value))).join(" · ");
</script>

<!-- The consent gate, asked once and rendered wherever a run is pressed.
     A snippet rather than a copy: a question's page and an experiment's
     run tab must not be able to drift into asking two different things
     about the same bench. -->
{#snippet benchNotEmpty()}
  <div class="ask" role="group" aria-label={t("the bench is not empty")}>
    <strong>{t("your bench is not empty")}</strong>
    <p>{t("This script writes into the bench you can see. Clear it first, or keep your work and run the experiment in fresh glassware beside it.")}</p>
    <div class="ask-actions">
      <button class="go" onclick={() => proceed("clear")}>{t("clear the bench, then run")}</button>
      {#if canFresh}<button class="go" onclick={() => proceed("fresh")}>{t("keep my work, run in new vessels")}</button>{/if}
      <button class="go" onclick={() => proceed("keep")}>{t("run on this bench as it is")}</button>
      <button class="link" onclick={() => (asking = false)}>{t("cancel")}</button>
    </div>
  </div>
{/snippet}

<!-- While a script runs the scrim goes transparent and stops swallowing
     pointer events: the whole point is that the learner watches the bench
     react, which they cannot do through a blurred sheet of glass. -->
<div
  class="scrim"
  class:running
  role="presentation"
  onclick={() => !running && onclose()}
  onkeydown={(e) => e.key === "Escape" && !running && onclose()}
>
  <dialog
    open
    class="panel"
    class:running
    bind:this={panelEl}
    onscroll={onPanelScroll}
    aria-modal={!running}
    aria-label={t("Research Library")}
    onclick={(e) => e.stopPropagation()}
  >
    {#if running}
      <!-- GUI-126: an account that can scroll, over controls that cannot.
           The account is the part that grows without limit — a step
           sentence, the bench's own lines, and at lv3 a routing paragraph
           — so it is the part that gives way. The controls are the press
           the learner repeats, and they stay put. Same shape as GUI-122's
           ruling for the bench pane, for the same reason. -->
      <div class="dock" class:waiting={awaiting} role="status" aria-live="polite">
        <div class="dock-account">
          <span class="dock-kicker">{awaiting ? t("your turn") : t("running on the bench")}</span>
          <strong>{open?.title ?? ""}</strong>
          <code>{step?.line ?? ""}</code>
          <!-- What this step is FOR, above the account of what it did.
               Stepped runs only: the sentence is there to be read, and a
               run that paces itself gives nobody time to read it. -->
          {#if stepping && step?.say}
            <p class="dock-say">{step.say}</p>
          {/if}
          <!-- What that line DID, in the bench's own words. The feed is
               already the record a learner reads when they type a command
               themselves, so quoting its tail here is the same account, not
               a second one written for the catalogue. -->
          {#if awaiting && stepReport}
            {#if stepReport.produced.length > 0}
              <ul class="dock-produced">
                {#each stepReport.produced as line, i (i)}
                  <li data-kind={line.kind}>{line.text}</li>
                {/each}
              </ul>
            {:else}
              <span class="dock-quiet">{t("the bench reported nothing for that step")}</span>
            {/if}
          {/if}
        </div>
        <div class="dock-controls">
          <span class="dock-count">{t("step {step} of {total}", { step: (step?.index ?? 0) + 1, total: step?.total ?? stepCount })}</span>
          {#if stepping}
            <!-- Mounted for the whole run, inert between steps: a control
                 that disappears after every press takes the keyboard's focus
                 with it, and this is the press a learner repeats. -->
            <button class="go dock-next" disabled={!awaiting} onclick={() => answer("next")}>{t("next step")}</button>
            <button class="stop" disabled={!awaiting} onclick={() => answer("rest")}>{t("run the rest for me")}</button>
          {/if}
          <button class="stop" onclick={stopRun}>{t("stop the run")}</button>
        </div>
      </div>
    {:else if !open}
      <header>
        <h2 id="catalog-title">{t("Research Library")}</h2>
        <!-- Two claims, because there are two kinds of thing here and one
             sentence over both of them would be false. The experiments
             keep the claim they earned; the questions get their own,
             which says out loud that some of them are refusals. -->
        <span class="hint">{t("{count} experiments — each one computed, checked, and yours to break", { count: experimentTotal })}</span>
        <!-- Only once the payload has actually arrived. The corpus index
             is fetched, so a line printed eagerly would read "and 0
             answered questions" for as long as the request took — a
             claim about the library, made before it was known. -->
        {#if kinds.capability > 0}
          <span class="hint">{t("and {count} answered questions, including the ones this bench refuses", { count: kinds.capability })}</span>
        {/if}
        <span class="hint">{t("{count} shown", { count: shown.length })}</span>
        <button class="icon-close" aria-label={t("close")} title={t("close")} onclick={onclose}>×</button>
      </header>

      {#if activeMission !== null}
        <button class="continue-lesson go" onclick={onclose}>
          {t("Continue lesson")} <span>{t(missionTitle(activeMission))}</span>
        </button>
      {/if}
      <details class="guided-lessons" bind:open={guidedOpen} ontoggle={onPanelScroll}>
        <summary>
          {t("Guided lessons")}
          {#if missions.length > 0}
            <small>{t("{done} of {total} complete", { done: session.completedMissions.size, total: missions.length })}</small>
          {/if}
        </summary>
        {#if guidedOpen && onlesson}
          <div class="guided-content">
            <GuidedLessons
              {missions}
              completed={session.completedMissions}
              active={activeMission}
              {caseBriefed}
              {oncasebriefed}
              onstart={onlesson}
              onabandon={onabandonlesson}
            />
          </div>
        {/if}
      </details>

      <!-- ONE row. The search box keeps its place beside the chips and the
           chips scroll sideways past it, so no filter ever wraps the list
           off the screen. -->
      <div class="filter-row">
        <input
          class="filter"
          type="search"
          placeholder={t("filter…")}
          bind:value={filters.query}
          aria-label={t("filter experiments")}
        />
        <div class="filter-rail">
          <!-- The facet that used to be a second dialog. A badge on every
               card says the same word, so the chip and the row agree. -->
          <div class="chips kinds" role="group" aria-label={t("what it is")}>
            <button class:on={filters.source === null} aria-pressed={filters.source === null} onclick={() => (filters.source = null)}>{t("everything")} <small>{all.length}</small></button>
            <!-- Never an empty chip: the shelf's own rule. A kind with no
                 rows offers a filter that selects nothing. -->
            {#each CATALOG_SOURCES.filter((source) => kinds[source] > 0) as source (source)}
              <button
                data-source={source}
                class:on={filters.source === source}
                aria-pressed={filters.source === source}
                onclick={() => (filters.source = filters.source === source ? null : source)}
              >{t(sourceLabelPlural(source))} <small>{kinds[source]}</small></button>
            {/each}
          </div>
          <div class="chips levels" role="group" aria-label={t("level")}>
            <button class:on={filters.level === null} aria-pressed={filters.level === null} onclick={() => (filters.level = null)}>{t("all")}</button>
            {#each CATALOG_LEVELS as level (level)}
              <button
                data-level={level}
                class:on={filters.level === level}
                aria-pressed={filters.level === level}
                onclick={() => (filters.level = filters.level === level ? null : level)}
              >{t(levelLabel(level))} <small>{counts[level]}</small></button>
            {/each}
          </div>
          <select bind:value={filters.topic} aria-label={t("topic")}>
            <option value={null}>{t("all topics")}</option>
            {#each topics as item (item.topic)}<option value={item.topic}>{item.label}</option>{/each}
          </select>
          <div class="chips durations" role="group" aria-label={t("how long it takes")}>
            <button class:on={filters.duration === null} aria-pressed={filters.duration === null} onclick={() => (filters.duration = null)}>{t("any length")}</button>
            {#each CATALOG_DURATIONS as band (band)}
              <button
                data-duration={band}
                class:on={filters.duration === band}
                aria-pressed={filters.duration === band}
                onclick={() => (filters.duration = filters.duration === band ? null : band)}
              >{t(durationLabel(band))}</button>
            {/each}
          </div>
          <div class="chips shelf-filter" role="group" aria-label={t("what you can reach")}>
            <button
              class="shelf-only"
              class:on={filters.shelfOnly}
              aria-pressed={filters.shelfOnly}
              onclick={() => (filters.shelfOnly = !filters.shelfOnly)}
            >{t("only what is on my shelf")}</button>
          </div>
          <div class="chips readiness-filter" role="group" aria-label={t("readiness")}>
            {#each [["all", "any readiness"], ["ready", "ready now"], ["missing", "missing something"]] as const as [value, label] (value)}
              <button class:on={filters.readiness === value} aria-pressed={filters.readiness === value} onclick={() => (filters.readiness = value)}>{t(label)}</button>
            {/each}
          </div>
          <div class="chips progress-filters" role="group" aria-label={t("completion status")}>
            {#each [["all", "all"], ["not-tried", "not tried"], ["completed", "completed"]] as const as [value, label] (value)}
              <button class:on={filters.progress === value} aria-pressed={filters.progress === value} onclick={() => (filters.progress = value)}>{t(label)}</button>
            {/each}
          </div>
          <select bind:value={filters.concept} aria-label={t("concept")}>
            <option value={null}>{t("all concepts")}</option>
            {#each concepts as item (item.concept)}<option value={item.concept}>{tSlug(item.concept)} ({item.count})</option>{/each}
          </select>
          <select bind:value={filters.curriculum} aria-label={t("curriculum")}>
            <option value={null}>{t("any curriculum")}</option>
            {#each placements as placement (placement.key)}
              <option value={placement.key}>{t(slugWords(placement.system))} — {t(placement.stage)}</option>
            {/each}
          </select>
          {#if filtering}
            <button class="chip clear" onclick={clearFilters}>{t("clear filters")}</button>
          {/if}
        </div>
      </div>

      {#if questionsExcluded}
        <p class="meta excluded-note">
          {t("{count} answered questions describe no materials, no concept and no curriculum stage, so this filter shows none of them.", { count: kinds.capability })}
          <button class="link" onclick={showQuestionsInstead}>{t("show the questions instead")}</button>
        </p>
      {/if}

      {#if filters.concept && related.length > 0}
        <p class="meta">
          {t("taught alongside:")}
          {#each related as r, i (r)}
            <button class="link" onclick={() => (filters.concept = r)}>{tSlug(r)}</button
            >{i < related.length - 1 ? ", " : ""}
          {/each}
        </p>
      {/if}

      {#if models.length > 0}
        <details class="model-library">
          <summary>{t("models and their boundaries")} <small>{models.length}</small></summary>
          <p class="meta">{t("Models explain within a domain. Their failure boundaries are part of the lesson, not fine print.")}</p>
          <div class="model-cards">
            {#each models as model (model.id)}
              <article class="model-card" data-model={model.id}>
                <h3>{modelText(model, "name")}</h3>
                <p>{modelText(model, "power")}</p>
                <h4>{t("explains")}</h4>
                <ul>{#each modelList(model, "explains") as claim}<li>{claim}</li>{/each}</ul>
                <h4>{t("fails at")}</h4>
                <ul class="boundaries">{#each modelList(model, "fails_at") as boundary}<li>{boundary}</li>{/each}</ul>
                {#if model.superseded_by}<p class="meta">{t("extended by")}: {tSlug(model.superseded_by)}</p>{/if}
                {#if model.embodied_by}<details><summary>{t("how the bench embodies it")}</summary><p>{model.embodied_by}</p></details>{/if}
              </article>
            {/each}
          </div>
        </details>
      {/if}

      <!-- The list is a WINDOW: `drawnRows` is the handful of grid rows
           near the viewport, each absolutely placed at its measured
           offset, inside a container stretched to the full height so the
           scrollbar is the whole library's. `role="list"` carries the
           FILTERED total and every card carries its position in it, so a
           screen reader is told "3 of 730" whether or not card 700 has
           ever been built. -->
      {#if shown.length === 0}
        <p class="empty">{t("nothing matches that filter")}</p>
      {:else}
        <div
          class="cards"
          class:windowed={windowed !== null}
          bind:this={cardsEl}
          role="list"
          aria-label={t("{count} shown", { count: shown.length })}
          onfocusin={onCardsFocusIn}
          onfocusout={onCardsFocusOut}
          style:height={windowed ? `${windowed.height}px` : null}
        >
        {#each drawnRows as row (row.index)}
          <div class="cards-row" role="presentation" data-row={row.index} style:top={row.top === null ? null : `${row.top}px`}>
        {#each shown.slice(row.start, row.end) as item, place (item.id)}
          {@const links = linksById.get(item.id) ?? null}
          <article
            role="listitem"
            aria-setsize={shown.length}
            aria-posinset={row.start + place + 1}
            data-id={item.id}
            data-level={item.level}
            data-status={item.status}
            data-run={item.run.kind}
          >
            <div class="card-head">
              <span class="kind" data-source={item.source}>{t(sourceLabel(item.source))}</span>
              <span class="level">{item.anyLevel ? t("at any level") : t(levelLabel(item.level))}</span>
              <!-- Omitted rather than rounded: a refusal ships no script,
                   and `minutesForSteps(0)` would have called it "about
                   2 min" of work nobody can do. -->
              {#if item.minutes > 0}
                <span class="minutes">{t("about {count} min", { count: item.minutes })}</span>
              {/if}
              <!-- Progress is a record of successful codex runs. A question
                   id is not a codex id, so "not tried" would be a claim
                   about a record that cannot exist for this row. -->
              {#if item.source !== "capability"}
                <span class="completion">{item.done ? "✓ " : ""}{t(item.done ? "completed" : "not tried")}</span>
              {/if}
              {#if item.support}
                <span class="support" data-support={item.support}>{t(item.support)}</span>
              {/if}
            </div>
            <h2>{item.title}</h2>
            {#if item.source === "capability"}
              <p class="hook">{t("material: {material}", { material: item.hook })}</p>
            {:else}
              <p class="hook">{item.hook}</p>
            {/if}
            {#if item.prompt && item.run.kind === "unanswered"}
              <p class="boundary" data-reason={item.prompt.reason_code}>
                {item.support === "missing"
                  ? t("Not runnable yet: {reason}", { reason: t(item.reason ?? "") })
                  : t("Answered by refusing: {reason}", { reason: t(item.reason ?? "") })}
                · {t("owner: {task}", { task: item.prompt.owning_task })}
              </p>
            {/if}
            {#if item.guided}
              <p class="safety-summary">{t(item.safety === "home" ? "home-friendly" : "school supervision")}{item.safetyRationale ? ` — ${item.safetyRationale}` : ""}</p>
            {/if}
            {#if item.observations[0]}<p class="preview"><strong>{t("look for")}</strong> {item.observations[0]}</p>{/if}
            {#if item.kits.length > 0}<p class="preview"><strong>{t("apparatus")}</strong> {item.kits.map((kit) => t(kit.title)).join(" · ")}</p>{/if}
            <!-- A question makes no claim about materials, so it is asked
                 for none. The corpus script names formulae (`add v1 NaCl
                 5g`) where the shelf is keyed by registry id, so deriving
                 a shopping list from it reported salt that is on the
                 shelf as missing. -->
            {#if item.source !== "capability"}
              <dl>
                <div><dt>{t("what you need")}</dt><dd>{item.needs.length > 0 ? words(item.needs) : t("nothing from the shelf")}</dd></div>
                <div><dt>{t("apparatus")}</dt><dd>{item.apparatus.length > 0 ? words(item.apparatus) : t("the bench as it stands")}</dd></div>
              </dl>
              <p class:ready={item.readyNow} class="readiness" data-ready-now={item.availabilityKnown ? item.readyNow : undefined} data-readiness-known={item.availabilityKnown}>
                {!item.availabilityKnown ? t("checking availability…") : item.readyNow ? `✓ ${t("ready now")}` : `${t("missing now")}: ${item.missingNeeds.length > 0 ? words(item.missingNeeds) : t("locked equipment")}`}
              </p>
              {#each item.access as catalogItem (catalogItem.id)}
                {@const note = accessNote(catalogItem)}
                {#if note}<p class="access-reason" data-catalog-reason={catalogItem.reason.reason}>{accessName(catalogItem)}: {note}</p>{/if}
              {/each}
            {/if}
            {#if item.boundary}<p class="boundary">{item.boundary}</p>{/if}
            {#if links && links.linkedLearning > 0}
              <div class="learning-progress" data-progress={links.progress}>
                <span>{t(`${links.progress} linked learning`)}</span>
                <strong>{links.completedLearning}/{links.linkedLearning}</strong>
              </div>
            {/if}
            {#if links && (links.capabilities.length > 0 || links.codex.length > 0 || links.lessonCompleted)}
              <div class="connections" aria-label={t("related learning and saved progress")}>
                <!-- No longer a hand-over to another dialog. The question
                     is a row of THIS index, so the link opens its page
                     here — which is the whole of GUI-105 in one button. -->
                {#each links.capabilities as id (id)}
                  {@const question = byId.get(id) ?? null}
                  {#if question}
                    <button class="related" onclick={() => openEntry(question)}>{t("related question")} <span>{question.title}</span> →</button>
                  {/if}
                {/each}
                {#each links.codex as id (id)}
                  <button class="related" onclick={() => { const found = byId.get(id); if (found) openEntry(found); }}>{t(codexLearningLabel(links.codexCompleted.includes(id)))} <span>{t(slugWords(id))}</span> →</button>
                {/each}
                {#if links.lessonCompleted}<span class="saved">✓ {t("guided completion saved")}</span>{/if}
              </div>
            {/if}
            {#if item.source === "codex" && authoredRelated(item).length > 0}
              <div class="connections" aria-label={t("continue with")}>
                {#each authoredRelated(item) as next (next.id)}
                  <button class="related" onclick={() => openEntry(next)}>{t("continue with")} <span>{next.title}</span> →</button>
                {/each}
              </div>
            {/if}
            <footer>
              <span class="topics">{item.topics.map((topic) => t(topicLabel(topic))).join(" · ")}</span>
              {#if item.run.kind === "boundary"}
                <span class="no-launch">{t("documented boundary")}</span>
              {:else if item.run.kind === "unanswered"}
                <!-- The reason is already on the card. What must NOT be
                     here is a button: every one of these rows either
                     ships an empty script or has no science behind it
                     yet, and a press that produces nothing is the
                     `inspect`-instead-of-`look` defect in a new costume. -->
                <span class="no-launch">{t("read, not run")}</span>
              {:else}
                <button class="run-here" onclick={() => act(item)}>{t(runTargetLabel(item.run, item.done))} →</button>
              {/if}
              <!-- An entry can offer more than one door — a script AND the
                   guided lesson written around it. The primary button is
                   whichever the content makes first; the others stay
                   reachable rather than being hidden by the choice. -->
              {#if item.lesson && item.run.kind !== "lesson"}
                <button class="also" onclick={() => onlesson?.(item.lesson!)}>{t(guidedLearningLabel(links?.lessonCompleted ?? false))} →</button>
              {/if}
              {#if item.quest && item.run.kind !== "quest"}
                <button class="also" onclick={() => onquest?.(item.quest!)}>{t("start quest")} →</button>
              {/if}
              <button class="details" aria-label={t("what this experiment covers")} title={t("what this experiment covers")} onclick={() => openEntry(item)}>i</button>
            </footer>
          </article>
        {/each}
          </div>
        {/each}
        </div>
      {/if}
    {:else}
      <header>
        <button class="back" aria-label={t("back")} onclick={() => (openId = null)}>←</button>
        <h2>{open.title}</h2>
        <button class="icon-close" aria-label={t("close")} title={t("close")} onclick={onclose}>×</button>
      </header>
      <p class="entry-meta">
        <span>{t(levelLabel(open.level))}</span>
        <span>{t("about {count} min", { count: open.minutes })}</span>
        <!-- Only where the content actually declares them. The codex export
             carries no supervision note and no computability verdict, and
             deriving one from an age band would be inventing a claim the
             entry never made. -->
        {#if open.guided}
          <span>{t(open.status)}</span>
          <span>{t(open.safety === "home" ? "home-friendly" : "school supervision")}</span>
        {/if}
        {#if open.support}
          <span class="kind" data-source={open.source}>{t(sourceLabel(open.source))}</span>
          <span class="support" data-support={open.support}>{t(open.support)}</span>
        {/if}
        <span>{open.topics.map((topic) => t(topicLabel(topic))).join(" · ")}</span>
      </p>
      {#if open.source !== "capability"}
        <p class:ready={open.readyNow} class="readiness" data-ready-now={open.availabilityKnown ? open.readyNow : undefined} data-readiness-known={open.availabilityKnown}>
          {!open.availabilityKnown ? t("checking availability…") : open.readyNow ? `✓ ${t("ready now")}` : `${t("missing now")}: ${open.missingNeeds.length > 0 ? words(open.missingNeeds) : t("locked equipment")}`}
        </p>
        {#each open.access as catalogItem (catalogItem.id)}
          {@const note = accessNote(catalogItem)}
          {#if note}<p class="access-reason" data-catalog-reason={catalogItem.reason.reason}>{accessName(catalogItem)}: {note}</p>{/if}
        {/each}
      {/if}
      {#if authoredRelated(open).length > 0}
        <div class="connections" aria-label={t("continue with")}>
          {#each authoredRelated(open) as next (next.id)}
            <button class="related" onclick={() => openEntry(next)}>{t("continue with")} <span>{next.title}</span> →</button>
          {/each}
        </div>
      {/if}

      {#if open.recipe.length > 0 || open.procedure.length > 0 || open.observations.length > 0 || open.kits.length > 0}
        <section class="structured-preview" aria-label={t("procedure preview")}>
          {#if open.recipe.length > 0}
            <h3>{t("recipe")}</h3>
            <ul>{#each open.recipe as line (line.ingredient)}<li><strong>{tSlug(line.ingredient)}</strong> — {line.quantity}{line.preparation ? ` · ${line.preparation}` : ""}</li>{/each}</ul>
          {/if}
          {#if open.kits.length > 0}
            <h3>{t("apparatus parts")}</h3>
            {#each open.kits as kit (kit.id)}
              <p><strong>{t(kit.title)}</strong>: {kit.parts.map((part) => t(part)).join(" · ")}</p>
            {/each}
          {/if}
          {#if open.procedure.length > 0}
            <h3>{t("steps")}</h3>
            <ol>{#each open.procedure as line}<li>{line}</li>{/each}</ol>
          {/if}
          {#if open.observations.length > 0}
            <h3>{t("look for")}</h3>
            <ul>{#each open.observations as line}<li>{line}</li>{/each}</ul>
          {/if}
        </section>
      {/if}

      {#if open.script}
        <nav class="tabs">
          {#each [["theory", "theory"], ["procedure", "procedure"], ["run", "predict & run"]] as const as [key, label] (key)}
            <button class:on={tab === key} aria-pressed={tab === key} onclick={() => (tab = key as typeof tab)}>{t(label)}</button>
          {/each}
        </nav>
      {/if}

      {#if open.prompt}
        <!-- A reviewed question's page: the question, what it is about,
             the script that would run, and then EITHER the run or the
             reason there is none. Never both, and never a button with
             nothing behind it. -->
        {@const said = localiseCapability(open.prompt, i18n.locale, t)}
        <p class="prose">{said.question}</p>
        <p class="meta">{t("material: {material}", { material: said.materialClass })} · {t(slugWords(open.prompt.topic))}</p>
        <!-- Keyed by position: the English tags are unique, but two of them
             can translate to one word, and a duplicate key is a crash
             rather than a repeated chip. -->
        <div class="tags">{#each said.tags as tag, index (index)}<span>{tag}</span>{/each}</div>
        {#if open.prompt.script.length > 0}
          <p class="script-label">{t("bench script")}</p>
          <pre class="script">{open.prompt.script.join("\n")}</pre>
        {/if}
        {#if open.run.kind === "question"}
          <p class="meta">{t("The bench runs this reviewed script and you read the answer off it. A question carries no authored prediction, so nothing is checked for you the way an experiment's expectations are.")}</p>
          {#if asking}
            {@render benchNotEmpty()}
          {:else}
            <button class="go" disabled={questionRunning !== null || session.busy} onclick={() => requestQuestionRun(open)}>
              {questionRunning === open.id ? t("running…") : t(runTargetLabel(open.run, open.done))}
            </button>
          {/if}
        {:else}
          <p class="boundary" data-reason={open.prompt.reason_code}>
            {open.support === "missing"
              ? t("Not runnable yet: {reason}", { reason: t(open.reason ?? "") })
              : t("Answered by refusing: {reason}", { reason: t(open.reason ?? "") })}
          </p>
          <p class="meta">{t("owner: {task}", { task: open.prompt.owning_task })}</p>
        {/if}
      {:else if !open.script}
        <!-- No script of its own: the honest page is what it is about, what
             it needs, where the model stops, and the door that does exist. -->
        <p class="prose">{open.hook}</p>
        {#if open.boundary}<p class="boundary">{open.boundary}</p>{/if}
        {#if open.safetyGuidance}<p class="safety-guidance"><strong>{t("before you begin")}</strong> {open.safetyGuidance}</p>{/if}
        <p class="meta">{t("you will need: {apparatus}", { apparatus: [...open.needs, ...open.apparatus].map((value) => t(slugWords(value))).join(", ") })}</p>
        {#if open.run.kind !== "boundary"}
          <button class="go" onclick={() => act(open)}>{t(runTargetLabel(open.run, open.done))}</button>
        {:else}
          <p class="meta">{t("documented boundary")}</p>
        {/if}
      {:else if tab === "theory"}
        {#if open.equation}<p class="equation">{open.equation}</p>{/if}
        <p class="prose">{theory}</p>
        {#if session.register !== "lv1" && open.concepts.length > 0}
          <p class="meta">{t("concepts: {concepts}", { concepts: open.concepts.map(tSlug).join(", ") })}</p>
        {/if}
        {#if session.register === "lv3" && (open.script.models?.length ?? 0) > 0}
          <p class="meta">{t("models: {models}", { models: open.script.models!.map(tSlug).join(", ") })}</p>
        {/if}
      {:else if tab === "procedure"}
        {#if open.safetyGuidance}<p class="safety-guidance"><strong>{t("before you begin")}</strong> {open.safetyGuidance}</p>{/if}
        {#if open.apparatus.length > 0}
          <p class="meta">{t("you will need: {apparatus}", { apparatus: open.apparatus.map(tSlug).join(", ") })}</p>
        {/if}
        {#if kitItems.length > 0}
          <KitStrip
            items={kitItems}
            register={session.register}
            target={session.selected}
            onadd={(line) => {
              void session.submit(line);
              onclose();
            }}
          />
        {/if}
        <pre class="script">{open.script.setup.script}</pre>
      {:else}
        {#if open.safetyGuidance}<p class="safety-guidance"><strong>{t("before you begin")}</strong> {open.safetyGuidance}</p>{/if}
        {#if prediction}
          <div class="predict">
            <p class="question">{tEngine(prediction, "question")}</p>
            {#each prediction.options as opt, i (i)}
              <button
                class="option"
                class:picked={predicted === i}
                class:right={result !== null && i === prediction.answer}
                class:wrong={result !== null && predicted === i && i !== prediction.answer}
                disabled={result !== null}
                onclick={() => (predicted = i)}
              >
                {optionText(prediction, i) ?? t(opt)}
              </button>
            {/each}
            {#if mustPredict}
              <p class="meta">{t("commit a prediction first — the reveal only teaches if you have.")}</p>
            {/if}
          </div>
        {/if}

        {#if asking}
          {@render benchNotEmpty()}
        {:else}
          <!-- The pace is chosen BEFORE the run, because during it there is
               nothing left to decide: a script already halfway through at
               420ms a line cannot be un-watched. -->
          <div class="pace" role="group" aria-label={t("how to run it")}>
            <span class="pace-label">{t("pace")}</span>
            {#each [["auto", "straight through"], ["step", "step by step"]] as const as [key, label] (key)}
              <button
                type="button"
                class="chip"
                class:on={runMode === key}
                aria-pressed={runMode === key}
                onclick={() => setRunMode(key)}
              >{t(label)}</button>
            {/each}
          </div>
          <button class="go" disabled={running || session.busy || mustPredict} onclick={() => requestRun()}>
            {t("run it on the bench")}
          </button>
          <p class="meta">
            {runMode === "step"
              ? t("{count} steps — you decide when each one goes", { count: stepCount })
              : t("{count} steps, run one at a time on the bench you can see", { count: stepCount })}
          </p>
        {/if}

        {#if refusedLine}
          <p class="meta refused">{t("the bench stopped at {line} — the rest of the script did not run", { line: refusedLine })}</p>
        {/if}
        {#if halted}
          <!-- The checker answers about the bench, and a bench can satisfy
               it after one line. Saying so is the difference between a
               verdict and a claim that the experiment was done. -->
          <p class="meta refused">{t("you stopped the run — the rest did not happen, and nothing was recorded")}</p>
        {/if}
        {#if result}
          <div class="verdict" class:ok={result.allOk}>
            <strong>{result.allOk ? t("the chemistry agrees") : t("not everything checked out")}</strong>
            <ul>
              {#each result.events as e (e.want)}
                <li class:ok={e.seen}>{e.seen ? "✓" : "✗"} {expectationLabel(e.want)}</li>
              {/each}
              {#each result.forbidden as f (f.want)}
                <li class:ok={!f.violated}>{f.violated ? `✗ ${t("occurred")}` : `✓ ${t("absent")}`}: {expectationLabel(f.want)}</li>
              {/each}
              {#if result.ph}
                <li class:ok={result.ph.ok}>
                  {result.ph.ok ? "✓" : "✗"} pH {result.ph.value?.toFixed(2) ?? "—"}
                  ({t("expected {range}", { range: `${result.ph.range.min ?? "…"}–${result.ph.range.max ?? "…"}` })})
                </li>
              {/if}
              {#if result.temperature_c}
                <li class:ok={result.temperature_c.ok}>
                  {result.temperature_c.ok ? "✓" : "✗"} {result.temperature_c.value?.toFixed(1) ?? "—"} °C
                  ({t("expected {range}", { range: `${result.temperature_c.range.min ?? "…"}–${result.temperature_c.range.max ?? "…"}` })})
                </li>
              {/if}
            </ul>
            <ComparisonResults rows={comparisons} />
            <button class="link" onclick={onclose}>{t("look at the bench")} →</button>
            {#if prediction && predicted !== null}
              {#if predicted === prediction.answer}
                <p class="meta">{t("your prediction held.")}</p>
              {:else}
                <p class="meta">
                  {t("the bench answered {answer}.", { answer: `“${optionText(prediction, prediction.answer) ?? t(prediction.options[prediction.answer] ?? "")}”` })}
                  {#if diagnosisForPick}
                    {tEngine(diagnosisForPick, "reveals")}
                    {#if diagnosisForPick.next}{t("Try: {next}", { next: tEngine(diagnosisForPick, "next") })}{/if}
                  {:else if prediction.misconception}
                    {tEngine(prediction, "misconception")}
                  {/if}
                </p>
              {/if}
            {/if}
          </div>
        {/if}
      {/if}
    {/if}
  </dialog>
</div>

<style>
  .continue-lesson {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: .3rem .75rem;
    margin-bottom: .65rem;
  }
  .continue-lesson span { font-weight: 500; }
  .guided-lessons {
    margin: 0 0 .75rem;
    border: 1px solid var(--edge);
    border-radius: 12px;
    background: var(--surface-raised);
  }
  .guided-lessons > summary {
    padding: .65rem .8rem;
    cursor: pointer;
    font-weight: 800;
  }
  .guided-lessons > summary small {
    margin-inline-start: .55rem;
    color: var(--dim);
    font-weight: 500;
  }
  .guided-content { padding: .15rem .8rem .8rem; }

  .model-library {
    margin: .75rem 0 1rem;
    border: 1px solid var(--edge);
    border-radius: 12px;
    padding: .65rem;
    background: color-mix(in srgb, var(--surface) 92%, var(--instrument));
  }
  .model-library > summary { cursor: pointer; font-weight: 800; }
  .model-library > summary small { color: var(--dim); }
  .model-cards {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(min(100%, 18rem), 1fr));
    gap: .65rem;
  }
  .model-card { border: 1px solid var(--edge); border-radius: 10px; padding: .75rem; }
  .model-card h3, .model-card h4 { margin: .2rem 0; }
  .model-card ul { padding-inline-start: 1.2rem; }
  .model-card .boundaries { border-inline-start: 3px solid var(--warn); }
  .scrim {
    position: fixed;
    inset: 0;
    background: var(--scrim);
    display: grid;
    place-items: center;
    /* Above the topbar (20) and the tools panel (40): at 10 this
       modal opened underneath the chrome and lost its heading. */
    z-index: 50;
    padding: 1rem;
  }
  /* The run is the experiment. While it happens the catalogue is a caption
     at the foot of the screen, not a lid on top of it. */
  .scrim.running {
    background: none;
    backdrop-filter: none;
    pointer-events: none;
    place-items: end center;
    padding: 0 0 1rem;
  }
  .panel {
    position: static;
    margin: 0;
    color: var(--ink);
    background: var(--bg);
    border: 1px solid var(--edge);
    border-radius: 12px;
    padding: 1rem;
    width: min(94vw, 860px);
    max-height: 90vh;
    overflow-y: auto;
  }
  /* GUI-126. The cap is the whole ruling: a caption may take at most a
     THIRD of the screen, and the bench keeps the rest.

     `max-height: none` was the old value and it was measured, in Chrome,
     against the deployed engine: at 1440x900 the running panel was 250 px
     and read as a caption; on a 390x844 phone it was 390 px — 46% of the
     viewport, 39% of the stage; and at 200% text zoom it was **713 px of
     900**, covering **100% of the stage**. That last reading is the
     owner's report in numbers: "the dialog is in the way, overlaying the
     complete bench".

     The cap is `vh` and not `rem` on purpose. It bounds a fixed overlay
     whose container IS the viewport, so a viewport percentage is a bound
     on the thing being bounded — and the regime that broke this is text
     zoom, under which every rem doubles and a rem-based cap doubles with
     the overflow it was meant to stop. (GUI-122's `45vh` mistake was the
     mirror of this one: there the container was a PANE, so vh bounded the
     wrong box. The rule is the same rule — measure the cap in the units
     of whatever actually contains it.)

     The `clamp` is the second half of the ruling, and it is the one place
     a rem belongs here. At 200% text zoom a 900 px viewport genuinely
     cannot hold a readable account AND a button row big enough to press
     inside 30% of itself: at a flat 30vh the controls took 190 of 270 px
     and the account was one clipped line. So the floor is **9 rem**, in
     the reader's own type size, and the caption grows to it rather than
     squeezing the account to nothing. At a 16 px root that is 144 px,
     well under 30vh, so nothing about the ordinary case changes; at a
     32 px root it is 288 px and wins, leaving the kicker and the title
     legible with the rest a scroll away.

     A larger floor was tried and rejected with the measurement: 11 rem
     bought a third line of account and cost 29 more points of covered
     stage (66% against 37%). The bench is the experiment, so the bench
     won. What actually fixes the 200% case is not geometry at all — most
     of that account is ONE lv3 routing paragraph, 454 characters of the
     step's 550 — and that is the verbosity switch's job, not this cap's.

     The ceiling is there so a very tall screen does not hand a caption a
     third of itself simply because it can. */
  .panel.running {
    pointer-events: auto;
    max-height: clamp(9rem, 30vh, 26rem);
    padding: 0.55rem 0.85rem;
    border-color: var(--hot);
    display: flex;
    flex-direction: column;
    /* The scroller is INSIDE, on the account. A scrolling panel would take
       the buttons off the bottom of the caption. */
    overflow: hidden;
  }
  .dock {
    display: flex;
    align-items: center;
    gap: 0.8rem;
    min-height: 0;
    flex: 1 1 auto;
  }
  .dock-account {
    display: flex;
    flex-direction: column;
    gap: 0.1rem;
    min-width: 0;
    min-height: 0;
  }
  .dock-controls {
    display: flex;
    align-items: center;
    gap: 0.5rem;
    /* Never the item that gives way: this is the press a learner repeats,
       and a "next step" button scrolled out of a capped caption is a run
       they cannot continue without finding the scrollbar first. */
    flex: none;
    margin-left: auto;
    flex-wrap: wrap;
  }
  .dock-kicker {
    color: var(--hot);
    font-size: 0.6rem;
    font-weight: 800;
    letter-spacing: 0.09em;
    text-transform: uppercase;
  }
  .dock code {
    font-size: 0.78rem;
    color: var(--dim);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .dock-count {
    color: var(--dim);
    font-size: 0.74rem;
    white-space: nowrap;
  }
  /* Waiting is a state, not a pause in the same state: the strip grows to
     hold the account of the step and says whose turn it is — up to the
     cap, at which point the ACCOUNT scrolls and the controls do not.
     A column rather than a wrapping row: in a wrapping row each line
     sizes to its own content, so the account cannot be told to give way
     and the controls get clipped by the cap instead. */
  .dock.waiting {
    flex-direction: column;
    align-items: stretch;
  }
  .dock.waiting .dock-account {
    flex: 1 1 auto;
    overflow-y: auto;
  }
  .dock.waiting .dock-controls {
    margin-left: 0;
    justify-content: flex-end;
  }
  /* The step's own sentence, above the bench's account of it: authored
     guidance and machine report are different kinds of claim, so they do
     not share a voice. */
  .dock-say {
    margin: 0.35rem 0 0;
    font-size: 0.9rem;
    line-height: 1.45;
    color: var(--ink);
    max-width: 58ch;
  }

  /* No max-height of its own since GUI-126. It had `5.5rem`, which is
     88 px at rest and 176 px at 200% text zoom — a nested scroller that
     grew in the one regime where the outer box needed it to shrink. The
     account above it is capped in viewport units and scrolls; a second
     scroller over the same text only hides half of it twice. */
  .dock-produced {
    list-style: none;
    margin: 0.2rem 0 0;
    padding: 0;
    font-size: 0.76rem;
  }
  .dock-produced li {
    color: var(--ink);
  }
  .dock-produced li[data-kind="error"],
  .dock-produced li[data-kind="refusal"],
  .dock-produced li[data-kind="hazard"] {
    color: var(--bad);
  }
  .dock-produced li[data-kind="note"],
  .dock-produced li[data-kind="nudge"] {
    color: var(--dim);
  }
  .dock-quiet {
    color: var(--dim);
    font-size: 0.76rem;
  }
  .dock-next {
    min-height: 36px;
    padding: 0.3rem 0.9rem;
    font-size: 0.78rem;
  }
  .pace {
    display: flex;
    align-items: center;
    gap: 0.35rem;
    margin-bottom: 0.5rem;
  }
  .pace-label {
    color: var(--dim);
    font-size: 0.62rem;
    font-weight: 800;
    letter-spacing: 0.08em;
    text-transform: uppercase;
  }
  .pace .chip {
    min-height: 36px;
  }
  .stop {
    background: var(--panel-raised);
    border: 1px solid var(--edge);
    border-radius: 8px;
    color: var(--ink);
    font: inherit;
    font-size: 0.78rem;
    padding: 0.3rem 0.8rem;
    min-height: 36px;
    cursor: pointer;
  }
  .stop:disabled {
    opacity: 0.5;
    cursor: default;
  }
  header {
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    gap: 0.7rem;
  }
  h2 {
    margin: 0;
    font-size: 1rem;
  }
  .hint {
    color: var(--dim);
    font-size: 0.76rem;
  }
  .kind {
    border: 1px solid currentColor;
    border-radius: 999px;
    padding: 0.1rem 0.4rem;
    font-size: 0.6rem;
    font-weight: 800;
    letter-spacing: 0.04em;
    text-transform: uppercase;
  }
  .kind[data-source="capability"] {
    color: var(--discovery);
  }
  .support {
    border: 1px solid currentColor;
    border-radius: 999px;
    padding: 0.1rem 0.4rem;
    font-size: 0.6rem;
  }
  .support[data-support="computed"],
  .support[data-support="curated"] {
    color: var(--success);
  }
  .support[data-support="boundary"],
  .support[data-support="missing"] {
    color: var(--warning);
  }
  .tags {
    display: flex;
    flex-wrap: wrap;
    gap: 0.25rem;
    margin: 0.45rem 0;
  }
  .tags span {
    padding: 0.15rem 0.35rem;
    border-radius: 5px;
    color: var(--dim);
    background: var(--panel-raised);
    font-size: 0.62rem;
  }
  .script-label {
    margin: 0.5rem 0 0.2rem;
    color: var(--dim);
    font-size: 0.6rem;
    font-weight: 850;
    letter-spacing: 0.1em;
    text-transform: uppercase;
  }
  .back {
    background: var(--panel-raised);
    border: 1px solid var(--edge);
    border-radius: 6px;
    color: var(--ink);
    font: inherit;
    font-size: 0.9rem;
    line-height: 1;
    padding: 0.3rem 0.6rem;
    cursor: pointer;
  }
  header :global(.icon-close) {
    margin-left: auto;
  }
  .entry-meta {
    display: flex;
    flex-wrap: wrap;
    gap: 0.5rem;
    margin: 0.4rem 0 0;
    color: var(--dim);
    font-size: 0.7rem;
  }
  .tabs {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.3rem;
    margin: 0.7rem 0;
  }
  .completion { color: var(--dim); font-size: .68rem; }
  .tabs button {
    background: none;
    border: 1px solid var(--edge);
    border-radius: 999px;
    color: var(--dim);
    font: inherit;
    font-size: 0.8rem;
    padding: 0.25rem 0.8rem;
    cursor: pointer;
  }
  .tabs button.on {
    color: var(--ink);
    border-color: var(--hot);
  }
  .equation {
    text-align: center;
    font-size: 0.95rem;
    margin: 0.4rem 0;
  }
  .prose {
    font-size: 0.88rem;
    line-height: 1.6;
    white-space: pre-wrap;
  }
  .meta {
    color: var(--dim);
    font-size: 0.78rem;
    margin: 0.3rem 0;
  }
  .refused {
    color: var(--bad);
  }
  .script {
    background: var(--panel);
    border: 1px solid var(--edge);
    border-radius: 8px;
    padding: 0.6rem 0.8rem;
    font-size: 0.8rem;
    overflow-x: auto;
  }
  .predict {
    display: flex;
    flex-direction: column;
    gap: 0.35rem;
    margin-bottom: 0.6rem;
  }
  .question {
    margin: 0.2rem 0;
    font-size: 0.9rem;
  }
  .option {
    text-align: left;
    background: var(--panel);
    border: 1px solid var(--edge);
    border-radius: 8px;
    color: var(--ink);
    font: inherit;
    font-size: 0.85rem;
    padding: 0.4rem 0.7rem;
    cursor: pointer;
    min-height: 40px;
  }
  .option.picked {
    border-color: var(--hot);
  }
  .option.right {
    border-color: var(--good);
  }
  .option.wrong {
    border-color: var(--bad);
  }
  .ask {
    border: 1px solid var(--hot);
    border-radius: 8px;
    padding: 0.6rem 0.8rem;
    margin: 0.4rem 0;
  }
  .ask p {
    color: var(--dim);
    font-size: 0.8rem;
    line-height: 1.45;
    margin: 0.3rem 0 0.6rem;
  }
  .ask-actions {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.4rem;
  }
  .go {
    background: var(--panel-raised);
    border: 1px solid var(--hot);
    border-radius: 8px;
    color: var(--ink);
    font: inherit;
    padding: 0.4rem 1rem;
    cursor: pointer;
    min-height: 40px;
  }
  .go:disabled {
    opacity: 0.5;
  }
  .verdict {
    margin-top: 0.7rem;
    border: 1px solid var(--bad);
    border-radius: 8px;
    padding: 0.6rem 0.8rem;
    font-size: 0.85rem;
  }
  .verdict.ok {
    border-color: var(--good);
  }
  .verdict ul {
    list-style: none;
    margin: 0.3rem 0;
    padding: 0;
  }
  .verdict li {
    color: var(--bad);
  }
  .verdict li.ok {
    color: var(--good);
  }

  /* ── One row of filters ────────────────────────────────────────────── */
  .filter-row {
    display: flex;
    align-items: center;
    flex-wrap: nowrap;
    gap: 0.5rem;
    /* The overflow has to happen in the rail, so nothing here may report a
       min-content width up to the dialog. */
    min-width: 0;
    margin: 0.6rem 0 0.2rem;
    padding-bottom: 0.3rem;
    border-bottom: 1px solid var(--edge);
  }
  .filter {
    flex: none;
    background: var(--panel);
    border: 1px solid var(--edge);
    border-radius: 999px;
    color: var(--ink);
    font: inherit;
    font-size: 0.8rem;
    padding: 0.25rem 0.8rem;
    width: 9rem;
    min-height: 36px;
  }
  /* The rail scrolls; the groups inside it never wrap. `flex: none` on the
     chips matters as much as `nowrap` — without it they shrink to fit and
     a long German label becomes an ellipsis instead of scrolling. */
  .filter-rail {
    display: flex;
    align-items: center;
    flex: 1;
    flex-wrap: nowrap;
    min-width: 0;
    gap: 0.5rem;
    overflow-x: auto;
    overscroll-behavior-x: contain;
    scrollbar-width: thin;
    padding-bottom: 0.2rem;
  }
  .filter-rail > * {
    flex: none;
  }
  .filter-rail button {
    flex: none;
    white-space: nowrap;
  }
  .chips {
    display: flex;
    flex-wrap: nowrap;
    gap: 0.25rem;
    margin: 0;
  }
  .chip,
  .chips button {
    background: var(--panel);
    border: 1px solid var(--edge);
    border-radius: 999px;
    color: var(--ink);
    font: inherit;
    font-size: 0.75rem;
    padding: 0.2rem 0.7rem;
    min-height: 36px;
    cursor: pointer;
  }
  .chip.on,
  .chips button.on {
    border-color: var(--hot);
  }
  .chips small {
    color: var(--dim);
  }
  .filter-rail select {
    min-height: 36px;
    max-width: 12rem;
    padding: 0 0.55rem;
    border: 1px solid var(--edge);
    border-radius: 999px;
    color: var(--ink);
    background: var(--panel);
    font: inherit;
    font-size: 0.75rem;
  }
  .link {
    background: none;
    border: 0;
    color: var(--cool);
    font: inherit;
    font-size: inherit;
    padding: 0;
    cursor: pointer;
    text-decoration: underline;
  }
  .empty {
    color: var(--dim);
    font-size: 0.8rem;
  }

  /* ── One card, whatever the entry is ───────────────────────────────── */
  /* The grid moved one level down, onto the ROW, so the list can draw a
     window of rows instead of all of them. `.cards` is now the container
     that owns the full height — the scrollbar stays the whole library's —
     and each row is placed at its measured offset inside it.

     The track sizing stays here rather than in the script: the component
     reads the RESOLVED `grid-template-columns` and `column-gap` back off
     a row, so the breakpoint below and this line are still the only place
     the column count is decided. */
  .cards {
    position: relative;
    margin-top: 0.6rem;
  }
  .cards-row {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(18rem, 1fr));
    align-content: start;
    gap: 0.7rem;
  }
  .cards.windowed .cards-row {
    position: absolute;
    left: 0;
    right: 0;
  }
  .cards article {
    display: flex;
    flex-direction: column;
    padding: 0.85rem;
    border: 1px solid var(--edge);
    border-radius: 16px;
    background: var(--panel);
  }
  /* The only visual difference between cards is a claim about the
     CONTENT: a documented boundary is not an experiment you can run, and
     saying so with a dashed edge is cheaper than a paragraph. */
  .cards article[data-run="boundary"] {
    border-style: dashed;
  }
  .card-head { display: flex; align-items: center; flex-wrap: wrap; gap: 0.35rem; }
  .level, .minutes, .no-launch {
    padding: 0.18rem 0.4rem;
    border-radius: 999px;
    font-size: 0.55rem;
    font-weight: 850;
    text-transform: uppercase;
  }
  .level { color: var(--bg); background: var(--hot); }
  .minutes { color: var(--cool); background: var(--panel-raised); }
  .card-head .completion { margin-left: auto; }
  .cards h2 { margin: 0.55rem 0 0.25rem; font-size: 1rem; }
  .hook { margin: 0; color: var(--dim); font-size: 0.74rem; line-height: 1.45; }
  dl { display: grid; gap: 0.35rem; margin: 0.7rem 0; }
  dl div { display: grid; grid-template-columns: 5rem 1fr; gap: 0.35rem; }
  dt { color: var(--dim); font-size: 0.58rem; font-weight: 800; text-transform: uppercase; }
  dd { margin: 0; font-size: 0.66rem; }
  .boundary { padding: 0.5rem; border-left: 3px solid var(--bad); font-size: 0.7rem; line-height: 1.45; }
  .safety-summary { margin: .35rem 0; color: var(--dim); font-size: .68rem; line-height: 1.4; }
  .safety-guidance { padding: .55rem; border-left: 3px solid var(--warn, var(--hot)); background: var(--panel-raised); font-size: .76rem; line-height: 1.45; }
  .preview { margin: .35rem 0; color: var(--dim); font-size: .68rem; line-height: 1.4; }
  .structured-preview { margin: .7rem 0; padding: .65rem .75rem; border: 1px solid var(--edge); border-radius: 9px; background: var(--panel-raised); }
  .structured-preview h3 { margin: .45rem 0 .25rem; color: var(--dim); font-size: .62rem; text-transform: uppercase; }
  .structured-preview h3:first-child { margin-top: 0; }
  .structured-preview ul, .structured-preview ol { margin: .2rem 0 .45rem; padding-left: 1.25rem; font-size: .74rem; line-height: 1.5; }
  .structured-preview p { margin: .2rem 0 .45rem; font-size: .74rem; line-height: 1.5; }
  .connections { display: flex; flex-wrap: wrap; gap: 0.3rem; margin: 0.2rem 0 0.35rem; }
  .readiness { margin: .35rem 0; color: var(--warning); font-size: .72rem; font-weight: 750; }
  .readiness.ready { color: var(--success); }
  .access-reason { margin: .2rem 0; color: var(--dim); font-size: .68rem; }
  .connections .related {
    padding: 0.3rem 0.45rem;
    border: 1px solid var(--edge);
    border-radius: 8px;
    color: var(--ink);
    background: var(--panel-raised);
    font: inherit;
    font-size: 0.62rem;
    cursor: pointer;
    text-align: left;
  }
  .connections .related span { color: var(--cool); }
  .saved {
    padding: 0.3rem 0.45rem;
    border-radius: 8px;
    color: var(--good);
    font-size: 0.62rem;
    font-weight: 800;
  }
  .cards article footer { display: flex; flex-wrap: wrap; align-items: center; gap: 0.5rem; margin-top: auto; padding-top: 0.65rem; }
  .topics { flex: 1; color: var(--dim); font-size: 0.6rem; }
  .cards article footer button {
    min-height: 40px;
    border: 1px solid var(--hot);
    border-radius: 9px;
    color: var(--ink);
    background: var(--panel-raised);
    font: inherit;
    font-size: 0.8rem;
    padding: 0.35rem 0.8rem;
    cursor: pointer;
    font-weight: 700;
  }
  .cards article footer button.also {
    border-color: var(--edge);
    font-weight: 600;
    font-size: 0.74rem;
  }
  .cards article footer button.details {
    min-width: 40px;
    border-color: var(--edge);
    font-style: italic;
  }
  .no-launch { color: var(--dim); }
  .learning-progress { display: flex; align-items: center; gap: 0.4rem; margin-top: 0.5rem; color: var(--dim); font-size: 0.62rem; }
  .learning-progress strong { margin-left: auto; }
  .learning-progress[data-progress="all"] { color: var(--good); }
  .learning-progress[data-progress="some"] { color: var(--cool); }

  @media (max-width: 760px) {
    .cards-row { grid-template-columns: 1fr; }
    .filter { width: 6.5rem; }
  }
</style>
