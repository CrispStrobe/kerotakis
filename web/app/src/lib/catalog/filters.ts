/**
 * Catalogue filter predicates, search matching, related-entry lookup, and
 * facet count aggregators.
 */
import { normalizeCatalogText, type ExperimentProgressFilter } from "../catalogSearch";
import {
  CATALOG_LEVELS,
  CATALOG_TOPICS,
  slugWords,
  type CatalogDurationBand,
  type CatalogEntry,
  type CatalogLevel,
  type CatalogSourceKind,
} from "./taxonomy";

// ── Filters ───────────────────────────────────────────────────────────

/** The rail asks the same question the per-record predicate answers. */
export type CatalogProgressFilter = ExperimentProgressFilter;

export interface CatalogFilters {
  /** Which kind of row, as a facet rather than as a separate door. */
  source: CatalogSourceKind | null;
  level: CatalogLevel | null;
  topic: string | null;
  duration: CatalogDurationBand | null;
  /** Only entries whose materials are all on the shelf right now. */
  shelfOnly: boolean;
  readiness: "all" | "ready" | "missing";
  progress: CatalogProgressFilter;
  /** `system` and `stage` joined by a tab, which no stage name contains. */
  curriculum: string | null;
  concept: string | null;
  query: string;
}

export const NO_CATALOG_FILTERS: CatalogFilters = {
  source: null,
  level: null,
  topic: null,
  duration: null,
  shelfOnly: false,
  readiness: "all",
  progress: "all",
  curriculum: null,
  concept: null,
  query: "",
};

export const PLACEMENT_SEPARATOR = "\t";

export function placementKey(placement: { system: string; stage: string }): string {
  return `${placement.system}${PLACEMENT_SEPARATOR}${placement.stage}`;
}

/** Does this entry answer everything the rail is currently asking? */
export function catalogEntryPasses(entry: CatalogEntry, filters: CatalogFilters): boolean {
  if (filters.source && entry.source !== filters.source) return false;
  if (filters.level && entry.level !== filters.level && !entry.anyLevel) return false;
  // i18n-ok: topic, level and duration are wire keys chosen from a chip,
  // never text a reader typed.
  if (filters.topic && !entry.topics.includes(filters.topic)) return false;
  if (filters.duration && entry.duration !== filters.duration) return false;
  if (filters.shelfOnly && !entry.onShelf) return false;
  if (filters.readiness === "ready" && !entry.readyNow) return false;
  if (filters.readiness === "missing" && (!entry.availabilityKnown || entry.readyNow)) return false;
  if (filters.progress === "completed" && !entry.done) return false;
  if (filters.progress === "not-tried" && entry.done) return false;
  if (filters.concept && !entry.concepts.includes(filters.concept)) return false;
  if (filters.curriculum
    && !entry.placements.some((placement) => placementKey(placement) === filters.curriculum)) {
    return false;
  }
  return catalogEntryMatches(entry, filters.query);
}

/**
 * Free text against everything the entry is, in both languages.
 *
 * `search` already holds the localized strings the card renders as well as
 * the canonical ones underneath, so typing "Säure" and typing "acid" both
 * find the same entry whichever language the interface is in.
 */
export function catalogEntryMatches(entry: Pick<CatalogEntry, "search">, query: string): boolean {
  const needle = normalizeCatalogText(query.trim().replaceAll("_", " ").replaceAll("-", " "));
  if (!needle) return true;
  return entry.search.some((value) =>
    normalizeCatalogText(slugWords(value)).includes(needle));
}

/**
 * Do these filters ask about something only an experiment has?
 *
 * A concept, a curriculum stage, a shelf of materials and a completion
 * record are properties of an experiment. A reviewed corpus question
 * carries none of them, so any of these axes drops all five hundred
 * question rows BY CONSTRUCTION rather than by failing to match — and a
 * reader watching the answers vanish from one box gets the same wrong
 * "no" the two doors used to give, only from inside one of them.
 *
 * So the rail says which filter is doing it. Pure, and here rather than in
 * the component, because "which filters a question cannot answer" is a
 * fact about the model and the tests have to be able to ask it.
 */
export function experimentOnlyFilters(filters: CatalogFilters): boolean {
  return filters.concept !== null
    || filters.curriculum !== null
    || filters.shelfOnly
    || filters.readiness !== "all"
    || filters.progress === "completed";
}

export function filterCatalogEntries(
  entries: readonly CatalogEntry[],
  filters: CatalogFilters,
): CatalogEntry[] {
  return entries.filter((entry) => catalogEntryPasses(entry, filters));
}

/** Exact authored relations only; never similarity or title matching. */
export function authoredRelatedEntries(
  entry: CatalogEntry,
  entries: readonly CatalogEntry[],
): CatalogEntry[] {
  return entries.filter((candidate) => {
    if (candidate.id === entry.id) return false;
    if (entry.codexLinks.includes(candidate.id) || candidate.codexLinks.includes(entry.id)) return true;
    if (entry.lesson && candidate.lesson === entry.lesson) return true;
    return entry.capabilities.some((id) => candidate.capabilities.includes(id));
  });
}

/**
 * How many entries sit at each level, for the chip counts.
 *
 * A chip's number has to be the number of rows that chip will show, so an
 * all-levels row — which passes every level filter — counts once under
 * each of them rather than once under its floor. A count that disagreed
 * with the list it labels is the defect, not a rounding.
 */
export function levelCounts(entries: readonly CatalogEntry[]): Record<CatalogLevel, number> {
  const counts: Record<CatalogLevel, number> = { starter: 0, intermediate: 0, advanced: 0 };
  for (const entry of entries) {
    if (entry.anyLevel) for (const level of CATALOG_LEVELS) counts[level] += 1;
    else counts[entry.level] += 1;
  }
  return counts;
}

/** Topics actually present, so the rail never offers an empty chip. */
export function presentTopics(entries: readonly CatalogEntry[]): string[] {
  const found = new Set<string>();
  for (const entry of entries) for (const topic of entry.topics) found.add(topic);
  return CATALOG_TOPICS.filter((topic) => found.has(topic));
}

/** Curriculum placements actually present, ordered by system then stage. */
export function presentPlacements(
  entries: readonly CatalogEntry[],
  locale: string,
): { key: string; system: string; stage: string }[] {
  const found = new Map<string, { key: string; system: string; stage: string }>();
  for (const entry of entries) {
    for (const placement of entry.placements) {
      const key = placementKey(placement);
      if (!found.has(key)) found.set(key, { key, ...placement });
    }
  }
  return [...found.values()].sort((a, b) =>
    a.system.localeCompare(b.system, locale) || a.stage.localeCompare(b.stage, locale));
}
