/**
 * ONE entry model for the whole catalogue.
 *
 * The catalogue used to be two catalogues wearing one component. Both
 * sources opened the same dialog and ran through the same runner, but they
 * were still drawn as two tiers: one a list of equation rows, the other a
 * grid of wordy cards, each with its own filters, its own idea of what a
 * card offers, and a name for the second tier that told a learner it was
 * for younger children. A learner therefore had to know which of the two
 * halves of the library their experiment lived in before they could look
 * for it, and the answer was an accident of which file the content shipped
 * in.
 *
 * So the two shapes are mapped into one view model here, and the component
 * draws exactly one kind of card. Where one source has a field the other
 * lacks, the missing value is DERIVED from what the entry actually says
 * rather than left as a hole the card has to hide:
 *
 *   - Codex level comes from curriculum placement; guided level is authored
 *     directly as learning progress, never inferred from age or supervision;
 *   - duration comes from the number of lines the bench will actually run
 *     (or, for an entry whose procedure is a guided lesson, from how much
 *     it puts on the bench), at one pace shared by both;
 *   - topics come from a single coarse vocabulary that BOTH sources map
 *     into, so one topic chip means the same thing wherever the entry came
 *     from. The fine-grained codex concepts survive underneath it, for
 *     search and for the entry panel.
 *
 * The point of the derivation is that a filter must be answerable for
 * every one of the ~168 entries. A filter that only half the library can
 * answer re-creates the tier split inside the filter bar.
 *
 * Nothing here renders. It takes a translator and a locale so the strings
 * it builds are the ones the reader will see (and therefore search), and
 * is otherwise pure.
 */
import {
  capabilityReasonText,
  capabilityRunnable,
  capabilitySearchText,
  localiseCapability,
  type CapabilityPrompt,
} from "./capabilities";
import { runnableLines } from "./catalogRunner";
import { normalizeCatalogText } from "./catalogSearch";
import { scriptKit, type CodexEntry } from "./codex";
import {
  guidedLearningLabel,
  kidsList,
  kidsRecipe,
  kidsText,
  type KidsExperiment,
  type KidsRecipeLine,
} from "./kidsCatalog";
import { kidsShelfKeys } from "./kidsSandbox";
import { KIDS_EQUIPMENT } from "./kidsEquipment";
import type { CatalogItem } from "./host/EngineHost";
import { catalogIdForApparatus } from "./equipmentCatalogue";

import {
  CATALOG_LEVELS,
  CATALOG_SOURCES,
  CORPUS_BANDS,
  SUPPORT_STATUS,
  capabilityTopics,
  codexTopics,
  durationBand,
  guidedTopics,
  minutesForSteps,
  slugWords,
  topicLabel,
  type CatalogDurationBand,
  type CatalogEntry,
  type CatalogLevel,
  type CatalogRunTarget,
  type CatalogSourceKind,
} from "./catalog/taxonomy";

export {
  CATALOG_DURATIONS,
  CATALOG_LEVELS,
  CATALOG_SOURCES,
  CATALOG_TOPICS,
  CORPUS_BANDS,
  CORPUS_TOPICS,
  MINUTES_PER_STEP,
  durationBand,
  durationLabel,
  levelLabel,
  minutesForSteps,
  slugWords,
  sourceLabel,
  sourceLabelPlural,
  topicLabel,
  type CatalogDurationBand,
  type CatalogEntry,
  type CatalogLevel,
  type CatalogRunTarget,
  type CatalogSourceKind,
  type CatalogTopic,
} from "./catalog/taxonomy";

export {
  NO_CATALOG_FILTERS,
  PLACEMENT_SEPARATOR,
  authoredRelatedEntries,
  catalogEntryMatches,
  catalogEntryPasses,
  experimentOnlyFilters,
  filterCatalogEntries,
  levelCounts,
  placementKey,
  presentPlacements,
  presentTopics,
  type CatalogFilters,
  type CatalogProgressFilter,
} from "./catalog/filters";

// ── Building the model ────────────────────────────────────────────────

export interface CatalogViewContext {
  locale: string;
  /** The shell's `t()`. Titles are searched in the language they are read. */
  translate: (value: string) => string;
  /** Codex ids whose run checked out, the one progress record. */
  completed: ReadonlySet<string>;
  /** Guided lessons the learner has finished, by mission id. */
  completedMissions?: ReadonlySet<string>;
  /** Shelf keys the learner can reach right now. */
  shelfKeys?: ReadonlySet<string>;
  /** Engine-owned availability answers, when they have arrived. */
  catalog?: ReadonlyMap<string, CatalogItem>;
}

function expectations(entry: Pick<CodexEntry, "expect">): string[] {
  const expect = entry.expect ?? {};
  const wanted = [...(expect.events ?? [])];
  if (expect.ph) wanted.push("ph");
  if (expect.temperature_c) wanted.push("temperature");
  return wanted;
}

function onShelf(needs: readonly string[], shelfKeys: ReadonlySet<string> | undefined): boolean {
  if (!shelfKeys || shelfKeys.size === 0) return false;
  return needs.length > 0 && needs.every((key) => shelfKeys.has(key));
}

function availability(
  needs: readonly string[],
  apparatus: readonly string[],
  context: Pick<CatalogViewContext, "shelfKeys" | "catalog">,
): Pick<CatalogEntry, "missingNeeds" | "access" | "readyNow" | "availabilityKnown"> {
  const availabilityKnown = context.catalog !== undefined && context.catalog.size > 0;
  const missingNeeds = needs.filter((key) => !context.shelfKeys?.has(key));
  const access = [...new Set([...needs, ...apparatus.map(catalogIdForApparatus)])]
    .flatMap((id) => context.catalog?.get(id) ?? []);
  return {
    missingNeeds,
    access,
    availabilityKnown,
    readyNow: availabilityKnown && missingNeeds.length === 0 && access.every((item) => item.available),
  };
}

/**
 * Every string a card DRAWS, in the language it is drawn in.
 *
 * The haystack is what makes windowing the list safe. Find-in-page can
 * only see the cards the browser has painted, so once the catalogue draws
 * a window rather than all seven hundred rows, `catalogEntryMatches` is
 * the ONLY way to reach a card by words that are on it. That turns a
 * missing haystack entry from a nuisance into a card a reader cannot
 * reach at all — so the rule is: if the card renders it, it is in here,
 * localised the way the card localises it, AND in its canonical form so a
 * pasted English phrase still lands in a German session.
 *
 * `catalogEntryMatches` folds accents and spaces slugs, so a registry key
 * is already searchable as itself. What it cannot do is translate, which
 * is why the localised twin has to be built here where the dictionary is.
 */
function asDrawn(
  values: readonly string[],
  translate: (value: string) => string,
): string[] {
  return values.map((value) => translate(slugWords(value)));
}

/** A recipe line as the preview prints it: the material, the amount, the prep. */
function recipeWords(lines: readonly KidsRecipeLine[]): string[] {
  return lines.flatMap((line) => [line.ingredient, line.quantity, line.preparation ?? ""]);
}

function fromCodex(entry: CodexEntry, context: CatalogViewContext): CatalogEntry {
  const words = slugWords(entry.id);
  const title = context.translate(words);
  const steps = runnableLines(entry.setup.script).length;
  const minutes = minutesForSteps(steps);
  const needs = scriptKit(entry.setup.script);
  const apparatus = entry.apparatus ?? [];
  const topics = codexTopics(entry);
  const rawEntry = entry as unknown as Record<string, unknown>;
  const localizedSummary = context.locale !== "en" && typeof rawEntry[`summary_${context.locale}`] === "string"
    ? (rawEntry[`summary_${context.locale}`] as string)
    : undefined;
  const summary = localizedSummary ?? entry.summary;
  // Order matters: the equation is the shortest true sentence about the
  // entry, and a card with no hook at all is the hole this model exists to
  // refuse. The title is the last resort, never an empty string.
  const hook = summary?.trim() || entry.equation?.trim() || title;
  const localizedSummaries = Object.entries(rawEntry)
    .filter(([k, v]) => k.startsWith("summary_") && typeof v === "string")
    .map(([, v]) => v as string);
  return {
    id: entry.id,
    source: "codex",
    title: title || words,
    hook,
    level: entry.progress,
    steps,
    minutes,
    duration: durationBand(minutes),
    needs,
    apparatus,
    topics,
    concepts: entry.concepts ?? [],
    placements: (entry.curriculum ?? []).map((p) => ({ system: p.system, stage: p.stage })),
    expectations: expectations(entry),
    run: { kind: "script", entry },
    script: entry,
    lesson: null,
    quest: null,
    capabilities: [],
    codexLinks: [],
    boundary: null,
    equation: entry.equation ?? null,
    status: "computed",
    support: null,
    prompt: null,
    anyLevel: false,
    reason: null,
    safety: null,
    safetyRationale: null,
    safetyGuidance: null,
    recipe: [],
    procedure: [],
    observations: [],
    kits: [],
    guided: null,
    done: context.completed.has(entry.id),
    onShelf: onShelf(needs, context.shelfKeys),
    ...availability(needs, apparatus, context),
    search: [
      entry.id,
      words,
      title,
      hook,
      entry.equation ?? "",
      // All summaries: `hook` is whichever one this locale draws, and the
      // English and translated siblings stay reachable for search.
      entry.summary ?? "",
      ...localizedSummaries,
      ...(entry.concepts ?? []),
      ...(entry.models ?? []),
      ...apparatus,
      ...needs,
      // The materials and the topic chips are drawn through the
      // dictionary (`t(slugWords(key))`), so the key alone left a German
      // reader unable to find a card by the words printed on it.
      ...asDrawn(apparatus, context.translate),
      ...asDrawn(needs, context.translate),
      ...topics,
      ...topics.map((topic) => context.translate(topicLabel(topic))),
      ...Object.values(entry.registers ?? {}),
    ],
  };
}

function fromGuided(
  entry: KidsExperiment,
  byId: ReadonlyMap<string, CodexEntry>,
  context: CatalogViewContext,
): CatalogEntry {
  const title = kidsText(entry, "title", context.locale);
  const hook = kidsText(entry, "phenomenon", context.locale);
  const boundary = entry.boundary ? kidsText(entry, "boundary", context.locale) : null;
  // Guided learning progress is authored. Supervision answers a different
  // question and must never move an experiment between learning bands.
  const script = (entry.codex ?? []).map((id) => byId.get(id)).find((found) => found != null) ?? null;
  const needs = kidsShelfKeys(entry.ingredients);
  const steps = script
    ? runnableLines(script.setup.script).length
    : Math.max(2, entry.ingredients.length + entry.apparatus.length);
  const minutes = minutesForSteps(steps);
  const codexLinks = (entry.codex ?? []).filter((id) => byId.has(id));
  const topics = guidedTopics(entry);
  const safetyRationale = entry.safety_rationale ? kidsText(entry, "safety_rationale", context.locale) : null;
  const safetyGuidance = entry.safety_guidance ? kidsText(entry, "safety_guidance", context.locale) : null;
  const procedure = kidsList(entry, "procedure", context.locale);
  const observations = kidsList(entry, "observations", context.locale);
  const kits = (entry.kits ?? []).flatMap((id) => {
    const kit = KIDS_EQUIPMENT.find((candidate) => candidate.id === id);
    return kit ? [kit] : [];
  });
  const lessonId = entry.lesson?.replace(/\.lab$/, "") ?? null;
  const lessonDone = lessonId !== null && (context.completedMissions?.has(lessonId) ?? false);
  const primaryCodexDone = script !== null && context.completed.has(script.id);
  // A guided experiment may offer several legitimate routes. Completing its
  // lesson OR its primary runnable Codex route means the experiment was done;
  // the linked-learning counter still reports each optional connection.
  const done = lessonDone || primaryCodexDone;
  return {
    id: entry.id,
    source: "guided",
    title: title || entry.title,
    hook: hook || entry.phenomenon,
    level: entry.progress,
    steps,
    minutes,
    duration: durationBand(minutes),
    needs,
    apparatus: entry.apparatus,
    topics,
    concepts: script?.concepts ?? [],
    placements: (script?.curriculum ?? []).map((p) => ({ system: p.system, stage: p.stage })),
    expectations: script ? expectations(script) : [],
    run: runTargetFor(entry, script),
    script,
    lesson: entry.lesson ?? null,
    quest: entry.quest ?? null,
    capabilities: entry.capabilities ?? [],
    codexLinks,
    boundary,
    equation: script?.equation ?? null,
    status: entry.status,
    support: null,
    prompt: null,
    anyLevel: false,
    reason: null,
    safety: entry.safety,
    safetyRationale,
    safetyGuidance,
    recipe: kidsRecipe(entry, context.locale),
    procedure,
    observations,
    kits,
    guided: entry,
    done,
    onShelf: onShelf(needs, context.shelfKeys),
    ...availability(needs, entry.apparatus, context),
    search: [
      entry.id,
      title,
      hook,
      boundary ?? "",
      entry.title,
      entry.phenomenon,
      entry.boundary ?? "",
      ...entry.topics,
      ...entry.ingredients,
      ...needs,
      ...entry.apparatus,
      // The localised lists as well as the canonical ones. `kidsList`
      // PREFERS a `_de` twin, so the day German procedures ship, an
      // English-only haystack would silently stop matching the words the
      // card is printing — the haystack narrowing itself with no edit.
      ...(entry.procedure ?? []),
      ...(entry.observations ?? []),
      ...procedure,
      ...observations,
      // Drawn on 58 cards as the safety line, and reachable from nowhere
      // else: `safety_rationale` was the one visible paragraph of a guided
      // card that the search could not see.
      entry.safety_rationale ?? "",
      entry.safety_guidance ?? "",
      safetyRationale ?? "",
      safetyGuidance ?? "",
      ...recipeWords(entry.recipe ?? []),
      ...recipeWords(kidsRecipe(entry, context.locale)),
      ...(entry.kits ?? []),
      ...kits.map((kit) => context.translate(kit.title)),
      ...asDrawn(entry.apparatus, context.translate),
      ...asDrawn(needs, context.translate),
      ...topics,
      ...topics.map((topic) => context.translate(topicLabel(topic))),
      ...(entry.capabilities ?? []),
      ...(entry.codex ?? []),
    ],
  };
}

function runTargetFor(entry: KidsExperiment, script: CodexEntry | null): CatalogRunTarget {
  if (script) return { kind: "script", entry: script };
  if (entry.lesson) return { kind: "lesson", file: entry.lesson };
  if (entry.quest) return { kind: "quest", id: entry.quest };
  if (entry.status === "computed" || entry.status === "partial") return { kind: "sandbox" };
  return { kind: "boundary" };
}

/**
 * One reviewed corpus question as a row of the one index.
 *
 * Only what the prompt ACTUALLY says. Where the codex and guided mappers
 * derive a missing field from the entry's own content, a question has no
 * content to derive several of them from, and the honest answer is to
 * leave those empty and let the card omit the row rather than to invent a
 * claim:
 *
 *   - `needs` and `apparatus` stay EMPTY even though the script names
 *     materials, because the script writes formulae (`add v1 NaCl 5g`)
 *     and the shelf is keyed by registry id (`sodium_chloride`). Running
 *     `scriptKit` over it would have reported "missing now: NaCl" for a
 *     salt that is on the shelf. `availabilityKnown` is therefore false
 *     and the readiness line is not drawn for a question at all.
 *   - `done` is false for every question, and the card draws no
 *     completion chip: progress is a record of successful codex runs, and
 *     a question id is not a codex id, so "not tried" would be a claim
 *     about a record that cannot exist.
 *   - `minutes` is the script's own length, and zero where there is no
 *     script; the card omits the chip at zero rather than rounding a
 *     refusal up to "about 2 min".
 */
function fromCapability(prompt: CapabilityPrompt, context: CatalogViewContext): CatalogEntry {
  const said = localiseCapability(prompt, context.locale, context.translate);
  const steps = prompt.script.length;
  const minutes = steps > 0 ? minutesForSteps(steps) : 0;
  const runnable = capabilityRunnable(prompt);
  const reason = capabilityReasonText(prompt);
  const topics = capabilityTopics(prompt);
  return {
    id: prompt.id,
    source: "capability",
    title: said.question,
    // The corpus's own classification of the material the question is
    // about, which is the shortest true sentence available about it.
    hook: said.materialClass,
    level: CORPUS_BANDS[prompt.age_band] ?? "starter",
    anyLevel: CORPUS_BANDS[prompt.age_band] === undefined,
    steps,
    minutes,
    duration: durationBand(minutes),
    needs: [],
    apparatus: [],
    topics,
    concepts: [],
    placements: [],
    expectations: [],
    run: runnable ? { kind: "question" } : { kind: "unanswered" },
    script: null,
    lesson: null,
    quest: null,
    capabilities: [prompt.id],
    codexLinks: [],
    boundary: null,
    equation: null,
    status: SUPPORT_STATUS[prompt.support],
    support: prompt.support,
    prompt,
    reason,
    safety: null,
    safetyRationale: null,
    safetyGuidance: null,
    recipe: [],
    procedure: [],
    observations: [],
    kits: [],
    guided: null,
    done: false,
    onShelf: false,
    missingNeeds: [],
    access: [],
    readyNow: false,
    availabilityKnown: false,
    search: [
      ...capabilitySearchText(prompt, context.locale),
      said.question,
      said.materialClass,
      ...said.tags,
      // The card draws `t(reason)`; the corpus ships only the machine
      // code. Holding the untranslated form alone meant a German reader
      // could read a refusal on a card and then find nothing by typing
      // the words they had just read.
      reason,
      context.translate(reason),
      ...topics,
      ...topics.map((topic) => context.translate(topicLabel(topic))),
    ],
  };
}

/** What the primary button on a card says, for each kind of action. */
export function runTargetLabel(target: CatalogRunTarget, done: boolean): string {
  switch (target.kind) {
    case "script":
      return "run it on the bench";
    case "lesson":
      // The same two words the card's secondary lesson button uses, so one
      // action never reads as two different offers.
      return guidedLearningLabel(done);
    case "quest":
      return "start quest";
    case "sandbox":
      return "explore in Sandbox";
    case "question":
      // Says what the reader GETS, which is not what an experiment gives
      // them: the reviewed script runs on the bench and they read the
      // answer off it. There is no authored expectation behind a corpus
      // question, so nothing is checked against a prediction — and a
      // button promising "run the experiment" would imply there were.
      return "run this question on the bench";
    case "unanswered":
      return "read why this one has no answer";
    default:
      return "read the documented boundary";
  }
}

/**
 * Both corpora as one list.
 *
 * Ordered by level and then by the title the reader sees, so the list a
 * German reader scrolls is alphabetical in German. Sorting on the id would
 * be stable but would look shuffled to everyone.
 */
export function catalogEntries(
  codex: readonly CodexEntry[],
  guided: readonly KidsExperiment[],
  context: CatalogViewContext,
): CatalogEntry[] {
  const byId = new Map(codex.map((entry) => [entry.id, entry]));
  const rank = (level: CatalogLevel) => CATALOG_LEVELS.indexOf(level);
  return [
    ...codex.map((entry) => fromCodex(entry, context)),
    ...guided.map((entry) => fromGuided(entry, byId, context)),
  ].sort((a, b) =>
    rank(a.level) - rank(b.level)
    || a.title.localeCompare(b.title, context.locale)
    || a.id.localeCompare(b.id, context.locale),
  );
}

/**
 * All three populations as one list, which is the whole point.
 *
 * Ordered by KIND first, then by level and title. Kind first because the
 * default list is what someone sees before they have asked anything, and
 * five hundred questions interleaved ahead of the experiments would bury
 * the runnable half of the library; a search still returns every matching
 * row, and the facet chip goes straight to the questions. Within a kind
 * the existing order stands: level, then the title the reader actually
 * sees, so a German list is alphabetical in German.
 *
 * `catalogEntries` above is deliberately left alone. It means "the
 * experiments", it is what the 252 is counted from, and a function whose
 * total silently grew by five hundred would be the false headline this
 * task exists to remove.
 */
export function oneIndex(
  codex: readonly CodexEntry[],
  guided: readonly KidsExperiment[],
  prompts: readonly CapabilityPrompt[],
  context: CatalogViewContext,
): CatalogEntry[] {
  const kind = (source: CatalogSourceKind) => CATALOG_SOURCES.indexOf(source);
  const rank = (level: CatalogLevel) => CATALOG_LEVELS.indexOf(level);
  return [
    ...catalogEntries(codex, guided, context),
    ...prompts.map((prompt) => fromCapability(prompt, context)),
  ].sort((a, b) =>
    kind(a.source) - kind(b.source)
    || rank(a.level) - rank(b.level)
    || a.title.localeCompare(b.title, context.locale)
    || a.id.localeCompare(b.id, context.locale),
  );
}

/**
 * How many rows of each kind, DERIVED from the rows themselves.
 *
 * The headline is built from this rather than from three constants,
 * because a count typed into a sentence is a count that stops being true
 * (#505: `models.toml` reported 100% German over 325 English strings).
 */
export function sourceCounts(entries: readonly CatalogEntry[]): Record<CatalogSourceKind, number> {
  const counts: Record<CatalogSourceKind, number> = { codex: 0, guided: 0, capability: 0 };
  for (const entry of entries) counts[entry.source] += 1;
  return counts;
}

/** The two experiment kinds, which are the only rows the bench can run. */
export function experimentCount(entries: readonly CatalogEntry[]): number {
  const counts = sourceCounts(entries);
  return counts.codex + counts.guided;
}

