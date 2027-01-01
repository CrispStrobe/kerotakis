/**
 * Catalogue taxonomy: source kinds, difficulty levels, duration bands,
 * coarse topic vocabulary, and corpus-to-topic/level mappings.
 */
import type { CapabilityPrompt, CapabilitySupport } from "../capabilities";
import type { CodexEntry } from "../codex";
import { runnableLines } from "../catalogRunner";
import type { CatalogItem } from "../host/EngineHost";
import type { KidsExperiment, KidsRecipeLine, KidsSafety, KidsStatus } from "../kidsCatalog";
import type { KidsEquipment } from "../kidsEquipment";

/**
 * WHAT a row is, which is now the reader's question and not the author's.
 *
 * This was "an INTERNAL identifier: never displayed", because the only two
 * values were two files the same kind of thing shipped in. A third
 * population is not that: a reviewed corpus question is genuinely a
 * different kind of row from a runnable experiment, and pretending
 * otherwise would claim the bench can run five hundred experiments when
 * sixty of those questions are refusals with no script at all.
 *
 * So the discriminant became the FACET — one badge, one filter, one
 * separately-labelled count per kind — rather than a second door. It stays
 * one vocabulary because the alternative (a parallel result type beside
 * `CatalogEntry`) means a second search predicate over a second shape,
 * and a second predicate is precisely how the two doors happened.
 */
export type CatalogSourceKind = "codex" | "guided" | "capability";

export const CATALOG_SOURCES: readonly CatalogSourceKind[] = ["codex", "guided", "capability"];

/**
 * What to CALL a kind on a badge.
 *
 * The two experiment kinds read as siblings and the question does not,
 * because the difference a reader needs is "will this run" and not "which
 * corpus authored it".
 */
export function sourceLabel(source: CatalogSourceKind): string {
  if (source === "codex") return "bench experiment";
  return source === "guided" ? "guided experiment" : "answered question";
}

/**
 * The same three kinds as a chip that carries a count.
 *
 * A separate string rather than a suffix, because German does not pluralise
 * by appending an "s" and a chip reading "answered question 500" is a chip
 * that has to be read twice.
 */
export function sourceLabelPlural(source: CatalogSourceKind): string {
  if (source === "codex") return "bench experiments";
  return source === "guided" ? "guided experiments" : "answered questions";
}

/** How far in a learner is, as a band rather than a tier. */
export type CatalogLevel = "starter" | "intermediate" | "advanced";

export const CATALOG_LEVELS: readonly CatalogLevel[] = ["starter", "intermediate", "advanced"];

/** Roughly how long it takes, as a band the filter can offer. */
export type CatalogDurationBand = "short" | "medium" | "long";

export const CATALOG_DURATIONS: readonly CatalogDurationBand[] = ["short", "medium", "long"];

/**
 * What "do this one" means for this entry.
 *
 * Every entry has one, so the card always has a primary action and the
 * model never hands the component a hole to paper over. Which one it is
 * follows the CONTENT — an entry with a script runs, an entry whose
 * procedure was written as a guided lesson opens that lesson — never which
 * corpus it shipped in.
 */
export type CatalogRunTarget =
  | { kind: "script"; entry: CodexEntry }
  | { kind: "lesson"; file: string }
  | { kind: "quest"; id: string }
  | { kind: "sandbox" }
  /** A corpus question whose reviewed script the bench will run. */
  | { kind: "question" }
  /**
   * A corpus question with NO run behind it — the answer is the reason.
   *
   * Separate from `boundary` because the two say different things: a
   * boundary is where a working model stops, while this is a question the
   * corpus reviewed and answered with a refusal (sixty of them, every one
   * shipping an empty script) or with "not modelled yet, owned by BRD-060"
   * (one). Both are answers. Neither is a button.
   */
  | { kind: "unanswered" }
  /** Documented model boundary: the honest answer is to read it. */
  | { kind: "boundary" };

export interface CatalogEntry {
  /** Stable id: the codex slug, or the guided task's own id. */
  id: string;
  source: CatalogSourceKind;
  /** Localized display title. Never empty. */
  title: string;
  /** One line on what happens. Never empty. */
  hook: string;
  level: CatalogLevel;
  /** Lines the bench would run, or the work an entry puts on it. */
  steps: number;
  minutes: number;
  duration: CatalogDurationBand;
  /** Shelf keys the entry needs, as the shelf spells them. */
  needs: string[];
  apparatus: string[];
  /** The shared coarse vocabulary. At least one, always. */
  topics: string[];
  /** The codex's fine-grained concepts, where the entry names any. */
  concepts: string[];
  /** Curriculum placements, as `system` / `stage` pairs. */
  placements: { system: string; stage: string }[];
  /** What the bench is expected to show, in the engine's own tags. */
  expectations: string[];
  run: CatalogRunTarget;
  /** The codex entry that can be opened and run, when there is one. */
  script: CodexEntry | null;
  lesson: string | null;
  quest: string | null;
  capabilities: string[];
  /** Codex entries this one cross-references, by id. */
  codexLinks: string[];
  /** Localized statement of where the model stops, when the entry has one. */
  boundary: string | null;
  equation: string | null;
  status: KidsStatus;
  /** The corpus's own verdict on a question row; null for an experiment. */
  support: CapabilitySupport | null;
  /** The corpus prompt behind a question row, for the script and the run. */
  prompt: CapabilityPrompt | null;
  /**
   * Authored as suitable at EVERY level, so no level chip may hide it.
   *
   * Twenty-four corpus questions are banded `all` rather than to a school
   * age. `level` still holds a value (the floor, so the row sorts and the
   * chip has something to say), but a row with this set passes the level
   * filter whatever it is asking — placing an all-levels question under
   * one band would be a claim the corpus did not make.
   */
  anyLevel: boolean;
  /** Why a question is answered the way it is, as words for the dictionary. */
  reason: string | null;
  /** Guided safety classification; Codex entries make no invented claim. */
  safety: KidsSafety | null;
  /** Localized safety explanation and action, independent of progress. */
  safetyRationale: string | null;
  safetyGuidance: string | null;
  recipe: KidsRecipeLine[];
  procedure: string[];
  observations: string[];
  kits: KidsEquipment[];
  /** The guided task behind this entry, for the sandbox hand-over. */
  guided: KidsExperiment | null;
  done: boolean;
  /** Everything it needs is on the learner's shelf right now. */
  onShelf: boolean;
  /** Exact reagent ids absent from the currently reachable shelf. */
  missingNeeds: string[];
  /** Exact engine catalog answers for requirements it knows. */
  access: CatalogItem[];
  /** Shelf requirements plus engine-known apparatus refusals. */
  readyNow: boolean;
  /** False until the engine has answered; unknown is neither ready nor missing. */
  availabilityKnown: boolean;
  /** Every string worth matching a query against, localized and canonical. */
  search: string[];
}

// ── Level ─────────────────────────────────────────────────────────────

/**
 * The label a level wears.
 *
 * A NAME, and only a name. The card used to print the age band beside it
 * ("ab 8 Jahren"), and that is the one thing this catalogue must not say:
 * every person is addressed here, an adult is welcome in "first steps",
 * and an age band beside a title reads as a permission slip ("not for
 * me"). The bands below sort the authored learning progression. Curriculum
 * placement remains separately searchable metadata and never chooses a band.
 */
export function levelLabel(level: CatalogLevel): string {
  if (level === "starter") return "first steps";
  return level === "intermediate" ? "going further" : "in depth";
}

// ── Duration ──────────────────────────────────────────────────────────

/**
 * One pace for both corpora.
 *
 * The runner already walks a script at a fixed pace with a beat between
 * steps, and a learner reads the account of each step; a minute and a half
 * a step is the honest arithmetic of that, rounded to something a card can
 * say. An entry the bench does not run has no lines to count, so its work
 * is counted instead — the materials and instruments it asks for, which is
 * what its lesson will walk the learner through.
 */
export const MINUTES_PER_STEP = 1.5;

export function minutesForSteps(steps: number): number {
  return Math.min(60, Math.max(2, Math.round(steps * MINUTES_PER_STEP)));
}

export function durationBand(minutes: number): CatalogDurationBand {
  if (minutes <= 5) return "short";
  return minutes <= 15 ? "medium" : "long";
}

export function durationLabel(band: CatalogDurationBand): string {
  if (band === "short") return "under 5 minutes";
  return band === "medium" ? "5 to 15 minutes" : "over 15 minutes";
}

// ── Topics ────────────────────────────────────────────────────────────

/**
 * The shared coarse vocabulary.
 *
 * Thirteen buckets, because the filter is a chip rail a thumb scrolls and
 * not a taxonomy: the guided corpus named twenty-eight topics and the
 * codex a hundred and fifty-seven concepts, which as one list is a
 * scrolling wall that answers no question. Both sources fold into these,
 * so "acids and bases" selects across the whole library rather than across
 * whichever half used that word.
 */
export const CATALOG_TOPICS = [
  "acids",
  "gases",
  "heat",
  "rates",
  "redox",
  "solutions",
  "crystals",
  "separations",
  "materials",
  "measurement",
  "food",
  "colour",
  "boundaries",
] as const;

export type CatalogTopic = (typeof CATALOG_TOPICS)[number];

export function topicLabel(topic: string): string {
  return TOPIC_LABELS[topic] ?? topic;
}

const TOPIC_LABELS: Record<string, string> = {
  acids: "acids and bases",
  gases: "gases and pressure",
  heat: "heat and energy",
  rates: "reaction rates",
  redox: "metals and electricity",
  solutions: "solutions and density",
  crystals: "crystals and precipitates",
  separations: "mixtures and separations",
  materials: "materials and surfaces",
  measurement: "measuring and testing",
  food: "food and the kitchen",
  colour: "colour and light",
  boundaries: "where the model stops",
};

/** The guided corpus's own topic words, folded into the shared vocabulary. */
const GUIDED_TOPICS: Record<string, CatalogTopic> = {
  acids: "acids",
  indicators: "acids",
  gases: "gases",
  pressure: "gases",
  heat: "heat",
  fire: "heat",
  rates: "rates",
  enzymes: "rates",
  redox: "redox",
  electricity: "redox",
  corrosion: "redox",
  metals: "redox",
  solutions: "solutions",
  water: "solutions",
  density: "solutions",
  crystals: "crystals",
  separations: "separations",
  mixtures: "separations",
  materials: "materials",
  polymers: "materials",
  surfaces: "materials",
  motion: "materials",
  measurement: "measurement",
  tests: "measurement",
  food: "food",
  health: "food",
  colour: "colour",
  light: "colour",
};

/**
 * Codex concepts, folded into the same vocabulary.
 *
 * Read in order, and every match counts: an entry that teaches both
 * `enthalpy-of-solution` and `freezing-point-depression` is honestly about
 * heat AND solutions, and hiding one of those from the filter would make
 * the chip lie about what it selects. An entry no rule recognises is not
 * dropped — it falls back to what the bench does with it.
 */
const CONCEPT_TOPICS: { topic: CatalogTopic; match: RegExp }[] = [
  { topic: "acids", match: /acid|base|alkal|(^|-)ph(-|$)|ph-calculation|buffer|proton|neutralis|pka|titration|equivalence|amphiprotic|autoprotolysis|conjugate|hydrolysis|polyprotic/ },
  { topic: "gases", match: /gas|combustion|open-system/ },
  { topic: "heat", match: /enthalpy|exotherm|endotherm|calorimetry|heat-capacity|hess|adiabatic|thermal|temperature|state-functions|freezing-point|combustion/ },
  { topic: "rates", match: /rate|kinetic|catalys|arrhenius|activation-energy|half-life|reaction-order|surface-area|shared-clock/ },
  { topic: "redox", match: /redox|oxidation|electron-transfer|activity-series|displacement|galvanic|nernst|electroly|faraday|sacrificial|potential|accumulators|hydrogen-as-a-rung|concentration-cells|corrosion|metal/ },
  { topic: "solutions", match: /solubility|dissolv|dilution|concentration|concentrated|ionic-strength|colligative|solutions|activity|common-ion|miscibility|hard-water|water-softening|permanent-hardness|descaling|degree-of-dissociation/ },
  { topic: "crystals", match: /crystallis|hydrate|waters-of-crystallisation|saturation|precipitat|insoluble|sparingly|ksp|solubility-product|calcination/ },
  { topic: "separations", match: /filtration|separation|evaporation|recovery|mixtures|spectator|mass-transfer/ },
  { topic: "materials", match: /material|surface|household-hazards/ },
  { topic: "measurement", match: /mass-accounting|conservation-of-mass|molar-mass|stoichiometric|limiting-reagent|excess-reagent|yield|amount-of-substance|element-budget|detection-limit|instrument-floor|before-and-after-measurement|fair-test|controlled-comparison|balanced-equations|charge-conservation|percentage|ionic-equations|test|negative-result|measurement/ },
  { topic: "colour", match: /colour|atomic-emission|indicator|flame/ },
  { topic: "boundaries", match: /model-boundar|stated-ignorance|unrendered-observable|species-without-a-database|kinetic-barrier|thermodynamic-versus-kinetic|kinetic-versus-thermodynamic|decomposition-threshold|computed-decomposition/ },
];

/**
 * The vocabulary an entry's own words never reach.
 *
 * Every entry must answer the topic filter, so an entry whose concepts no
 * rule recognised (or which names no concepts at all — the export does not
 * promise them) is placed by what its script actually does on the bench.
 * That is a weaker signal than a concept, which is exactly why it is the
 * fallback and not the rule.
 */
const VERB_TOPICS: { topic: CatalogTopic; match: RegExp }[] = [
  { topic: "measurement", match: /^(measure|balance|weigh)\b/ },
  { topic: "separations", match: /^(filter|decant|drain|distil|centrifuge|magnet|chromatograph)\b/ },
  { topic: "redox", match: /^(electrolyse|cell)\b/ },
  { topic: "heat", match: /^(heat|cool|bunsen|ignite)\b/ },
  { topic: "crystals", match: /^evaporate\b/ },
  { topic: "gases", match: /^(seal|sweep|regulate)\b/ },
];

export function codexTopics(entry: Pick<CodexEntry, "concepts" | "setup" | "expect">): string[] {
  const words = (entry.concepts ?? []).join(" ");
  const found = new Set<string>();
  for (const rule of CONCEPT_TOPICS) {
    if (rule.match.test(words)) found.add(rule.topic);
  }
  if (found.size === 0) {
    const lines = runnableLines(entry.setup.script);
    for (const rule of VERB_TOPICS) {
      if (lines.some((line) => rule.match.test(line))) found.add(rule.topic);
    }
  }
  // Still nothing recognised: it is a reaction on a bench, which is the
  // one thing every entry in this library has in common.
  if (found.size === 0) found.add("solutions");
  return [...found].sort();
}

/**
 * The corpus's eight topics, folded into the same shared vocabulary.
 *
 * Authored, one line per corpus topic, because the corpus words are
 * coarser than the chips: `burn_and_oxidise` is honestly about heat AND
 * about metals-and-electricity, and `handle_and_inspect` is about
 * materials AND about measuring. A rule that picked one of those would
 * make the chip lie about what it selects, so both are recorded.
 *
 * Nothing is inferred from the topic string itself: the eight are a
 * closed set the exporter writes, and a ninth arriving unmapped falls
 * through to the tags, which run through the SAME `CONCEPT_TOPICS` the
 * codex does — so one topic chip means one thing across all three
 * populations.
 */
export const CORPUS_TOPICS: Record<string, CatalogTopic[]> = {
  acids_bases_and_gases: ["acids", "gases"],
  burn_and_oxidise: ["heat", "redox"],
  food_and_life: ["food"],
  handle_and_inspect: ["materials", "measurement"],
  heat_and_cool: ["heat"],
  materials: ["materials"],
  mix_and_dissolve: ["solutions"],
  separate: ["separations"],
};

export function capabilityTopics(prompt: CapabilityPrompt): string[] {
  const found = new Set<string>(CORPUS_TOPICS[prompt.topic] ?? []);
  const vocabulary = [prompt.topic, prompt.material_class, ...prompt.tags].join(" ");
  for (const rule of CONCEPT_TOPICS) {
    if (rule.match.test(vocabulary)) found.add(rule.topic);
  }
  // A refusal and a not-yet-modelled question are both statements about
  // where this bench stops, which is a topic the catalogue already has.
  if (prompt.support === "boundary" || prompt.support === "missing") found.add("boundaries");
  if (found.size === 0) found.add("solutions");
  return [...found].sort();
}

/**
 * The corpus's school-age band, read as the catalogue's learning band.
 *
 * The corpus bands by school age and the catalogue never shows an age —
 * every person is addressed here, and an age beside a question reads as a
 * permission slip. The three bands already stand for the three learning
 * levels, which is the mapping the explorer's own `BAND_LABELS` table made
 * by hand; it lives here now so ONE vocabulary answers the level chip for
 * all three populations. `all` is not a band and gets `anyLevel` instead.
 */
export const CORPUS_BANDS: Record<string, CatalogLevel> = {
  age9_to12: "starter",
  age13_to15: "intermediate",
  age16_to18: "advanced",
};

/**
 * The corpus's support verdict, in the catalogue's coarser status words.
 *
 * `status` is the catalogue's own five-word vocabulary and a question row
 * still has to answer it. The corpus's word is kept VERBATIM in `support`
 * and is what the badge shows, so nothing here is what the reader is
 * told — this only feeds the `data-status` attribute and keeps the field
 * from being a hole. `curated` and `qualitative` become `partial` because
 * a reviewed route is not a computed one, and saying `computed` for them
 * would be the overclaim.
 */
export const SUPPORT_STATUS: Record<CapabilitySupport, KidsStatus> = {
  computed: "computed",
  curated: "partial",
  qualitative: "partial",
  boundary: "boundary",
  missing: "unreachable",
};

export function guidedTopics(entry: Pick<KidsExperiment, "topics" | "boundary">): string[] {
  const found = new Set<string>();
  for (const topic of entry.topics) {
    const coarse = GUIDED_TOPICS[topic];
    if (coarse) found.add(coarse);
  }
  if (entry.boundary) found.add("boundaries");
  if (found.size === 0) found.add("solutions");
  return [...found].sort();
}


/** A slug as a card says it: hyphens are not a word separator on screen. */
export function slugWords(value: string): string {
  return value.replaceAll("-", " ").replaceAll("_", " ");
}
