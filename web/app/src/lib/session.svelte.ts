/**
 * Session state: a projection of the engine, plus interaction state.
 *
 * The engine is the only holder of chemistry state (PROTOCOL.md non-goal
 * list); this class holds what the UI needs to paint — the latest scene,
 * the feed, the register — and routes every user intention through the
 * EngineHost as a command line. Every GUI gesture ends up here as the
 * operator text it compiled to, which is what makes the feed a lab
 * notebook, a screen-reader surface, and a scripting teacher at once.
 *
 * Undo is replay (ROADMAP-GUI.md interaction principle 2): the engine is
 * deterministic and `reset` + `runScript` reproduce any prefix of the
 * command log exactly, so the session never snapshots chemistry itself.
 */

import type { EngineHost, ParticleCensus, Scene, SceneVessel, ScriptResult, SuggestReply } from "./host/EngineHost";
import { EngineError } from "./host/EngineHost";
import { KINDS, solidBed } from "./glassware";
import { emulsionPlayback } from "./emulsionMotion";
import { studyRange, type StudyVariable, type StudyRow } from "./labWork";
import { buildTitrateLine, type TitrationSetup } from "./titration";
import { isChartSpec, type ChartSpec } from "./chart";
import { precipitations, type Precipitation } from "./reactionMicroscope";
import { clearedFoam, foamPulse } from "./foamPulse";
import { equationsFromEvents } from "./benchEquation";
import {
  completeIonic,
  latestNetIonic,
  isNetIonic,
  spectatorPhrase,
  type CompleteIonic,
  type NetIonic,
} from "./ionic";
import { type Lesson, parseLesson } from "./lesson";
import { lessonProse } from "./lessonProse";
import { benchDiffersFromFresh, benchOccupied } from "./catalogRunner";
import { schedule, type Playback } from "./replay";
import type { AnswerRefusal, QuestOutput } from "./host/EngineHost";
import {
  FALLBACK_MOLAR_VOLUME_L,
  INSTRUMENT_READING_MS,
  effectFromEvent,
  vesselOf,
  type Effect,
  effectWindowMs,
  modelledLifetimeMs,
} from "./magnitudes";
import { i18n, t } from "./i18n.svelte";
import { registerText } from "./registerText";
import { missionTitle } from "./storyProgress";
import { caseAwardedTools, contaminatedSampleComplete } from "./storyChapter";
import { access as catalogAccess, catalogMap, type CabinetStatus, type CatalogMap } from "./catalogProgress";
import type { GrammarRow } from "./completions";
import { isStoryDispenseEvent, kitSpeciesFromOperator, persistStockUsed, restoreStockUsed, stockRemaining, suppliedSpecies, suppliedSpeciesFromOperator, STORY_STOCK_KEY } from "./storyStock";
import type { LabMode } from "./worldState";
import { parseElementCoverage, type ElementCoverageReport } from "./elements";
import {
  completedRoute,
  outcomeComplete,
  outcomeMissionContract,
  routeProgress,
  secureOutcomeEvidence,
  type OutcomeMissionContract,
} from "./outcomeMission";
import { carryOn, summarizeResult, type ResultSummary } from "./resultSummary";
import {
  buildProvenance,
  carryRouting,
  type CarriedRouting,
  type ProvenanceReport,
  type ProvenanceStep,
} from "./provenance";
import { liquidState } from "./fx/liquidState";
import { resultFeedEntries } from "./journalFeed";
import { codexEventClaims } from "./codex";
import { incidentNotebookEvidence } from "./incidents";
import { collapseTick, type TickRun } from "./tickCollapse";

export type FeedEntry = {
  kind: "command" | "line" | "error" | "refusal" | "note" | "user-note" | "hazard" | "chart" | "nudge" | "claim";
  text: string;
  /** ISO timestamp for learner-authored journal notes. */
  createdAt?: string;
  /**
   * Session STATUS rather than observation: whether the solver is attached,
   * and whether a save came back. The journal header renders these four as
   * one icon each with their sentence as the tooltip, instead of stacking
   * two paragraphs above every log; the notebook export still writes them
   * out as the notes they are.
   */
  status?: "bench-live" | "bench-shipped" | "restored" | "restore-failed" | "cabinet-silent" | "cabinet-answered";
  /** Hazard entries: the engine's severity, for the card's chip. */
  severity?: string;
  hazardText?: string;
  realWorld?: string;
  /** Chart entries: the Chart JSON v1 spec to render. */
  chart?: ChartSpec;
  solverProvenance?: ProvenanceReport;
  modelLimits?: string[];
  assumption?: string;
  warnings?: string[];
  /** Collapsed-tick marker: how many identical ticks the block above stands for. */
  repeat?: number;
};

export type ShelfItem = {
  key: string;
  name: string;
  formula: string;
  phase: string;
  /** Reflective colour of the substance itself, when curated. */
  srgb?: [number, number, number] | null;
  /** Computed transmitted tint of a 0.1 M solution through 1 cm. */
  solution_srgb?: [number, number, number] | null;
  /** Characteristic flame colour word, when curated. */
  flame?: string | null;
  /** Curated appearance word ("white", "colourless", …). */
  appearance?: string | null;
  /** Reactive-group hazard labels (CAP-11); empty when none apply. */
  hazards?: string[];
  provenance?: string | null;
  /** False = nobody has assessed this species — say so, don't imply safe. */
  hazard_assessed?: boolean;
  /** Density in g/mL (engine registry) — the fluid overlay's buoyancy. */
  density?: number;
  /**
   * Litres one mole of the pure substance occupies (GUI-099), derived by the
   * engine from the same registry mass and density rather than recomputed
   * here. It is what sizes a precipitate's grains, and unlike the scene's
   * `solids[].volume_l` it is still there after the solid has left the
   * vessel — a species that precipitates and redissolves in one step leaves
   * no scene row to read.
   */
  molar_volume_l_per_mol?: number;
  /** A versioned named mixture/object rather than a pure species. */
  material?: boolean;
  /**
   * E1: a common stock solution standing as its own bottle (lv1/lv2 shelf,
   * key `hydrochloric_acid_37_percent`): the solute key and the
   * concentration label the engine composes.
   */
  stock?: { species: string; label: string };
  /** Engine-owned recipe explanation for named mixtures and objects. */
  material_details?: {
    basis: "mass_fraction" | "mole_fraction" | "volume_fraction";
    confidence: "measured" | "curated" | "estimated" | "surrogate";
    components: { key: string; lower: number; upper: number }[];
    unresolved?: { lower: number; upper: number } | null;
    preparation?: string | null;
    lot_assumptions: string[];
    source_id: string;
  };
  /**
   * GUI-093 shelf-role inputs. All additive: an older engine build omits
   * them and `reagentRoles.ts` falls back to what `hazards` still says.
   */
  /** Unflattened `kerotakis_safety::groups` rows ("acid_strong", …). */
  reactive_groups?: string[];
  /** Element counts from the engine's formula parser. */
  elements?: Record<string, number>;
  /** Net charge from the same parse; 0 for a neutral species. */
  charge?: number;
  /** In `kerotakis_core::indicator::INDICATORS`. */
  indicator?: boolean;
  /** A solvent the engine models solutions in (water, or an organic one). */
  solvent?: boolean;
  /** Materials only: the registry keys of what the mixture is made of. */
  components?: string[];
  /** Biochemical discovery metadata supplied by the engine. */
  enzyme_family?:
    | "lactase"
    | "protease"
    | "lipase"
    | "catalase"
    | "pepsin"
    | "bromelain";
  protein?: boolean;
  capability?: "modeled_reaction" | "modeled_activity" | "modeled_observation" | "identity_only";
};

export type MissionDebrief = {
  id: string;
  evidence: string[];
  firstCompletion: boolean;
  completedTotal: number;
  /** Which of several valid solutions this learner actually took. Null where
   * the mission offers only one, so the debrief stays quiet about a choice
   * that was never offered. */
  route: string | null;
  /** The instrument a closed case just earned, on the one run that closed
   * it. Null otherwise — including on every later replay, because the award
   * is derived from the leads and was already earned. */
  caseAward: string | null;
};

/**
 * One `discard vN` receipt: what the bench's waste container just took.
 *
 * Kept structured rather than as the engine's rendered sentence, because
 * the station wants the grams on their own and the sentence is already in
 * the feed. `species` are engine species ids; `materials` are the portions
 * the engine deliberately does not resolve into species (milk, vinegar),
 * counted in the grams but absent from the species list.
 */
export type DiscardRecord = {
  vessel: number;
  gramsTotal: number;
  molesTotal: number;
  species: string[];
  materials: string[];
};

export const REGISTERS = [
  { level: "lv1", label: "Look" },
  { level: "lv2", label: "Measure" },
  { level: "lv3", label: "Model" },
] as const;

/** The slice of Web Storage the session needs — injectable for tests,
 * absent (null) where storage is unavailable. */
export interface StorageLike {
  getItem(key: string): string | null;
  setItem(key: string, value: string): void;
  removeItem(key: string): void;
  /** Optional batched write: several keys promoted as ONE save, so a
   * multi-part outcome cannot be half-recorded. Storage that cannot do it
   * (a plain Web Storage, a test double) simply omits it and the session
   * falls back to sequential writes. */
  setItems?(changes: Readonly<Record<string, string>>): void;
}

const SAVE_KEY = "kero.session.v1";
type SavedLesson = {
  name: string;
  source: string;
  cursor: number;
  baseline: number;
  secured: string[];
  evidence: string[];
};
/** Learner progress: ids of codex entries whose run checked out. Kept
 * apart from the bench save — clearing the bench must not unlearn. */
const DONE_KEY = "kero.codex.done.v1";
/** Stable lesson ids completed in Story. ModeStorage keeps this out of Sandbox. */
const MISSION_DONE_KEY = "kero.missions.done.v1";

/**
 * How many times the catalog is asked before the shelf says nobody answered.
 *
 * **Why it retries at all.** The round trip is a message to a worker that
 * is still starting a multi-megabyte wasm engine. A first ask can lose to
 * that boot, and losing to a boot is the textbook transient failure: the
 * same question asked a second later gets an answer. Before this, the one
 * `catch {}` turned every such loss into a permanently blank cabinet.
 *
 * **Why it stops, and stops HERE.** Three asks and two waits is at most
 * 1.6 s of patience. That is enough to outlast a worker boot and a dropped
 * message, and short enough that a learner who will never get an answer —
 * a deployment pairing a new app bundle with an older engine that has no
 * `catalog` method at all, which is exactly how this was reproduced — is
 * told so inside two seconds rather than watching a shelf that says "still
 * checking" forever. A retry with no last attempt is a worse failure than
 * the silence it replaces: it never has to say anything true, because it
 * can always claim to be about to succeed. So the loop has a last attempt,
 * and the last attempt's job is to speak.
 *
 * **Why nothing retries after that.** `refreshCatalog` is already re-run
 * whenever an input to the answer changes — the mode, the completed count,
 * a closed case's award, a mission kit. A cabinet that recovers is
 * therefore re-asked by the next thing the learner does, and says so when
 * it answers. A background poller would add a second, invisible retry
 * policy on top of this one and would keep a broken deployment quiet.
 */
const CATALOG_ATTEMPTS = 3;

/**
 * The waits between those asks, in milliseconds: geometric, ×3.
 *
 * 400 ms is longer than a healthy round trip by an order of magnitude, so
 * the second ask is a genuine second chance rather than a duplicate of the
 * first; 1200 ms then covers a slow boot without pushing the verdict past
 * two seconds. Deliberately a literal list rather than a formula — the
 * number of waits is `CATALOG_ATTEMPTS - 1`, and a list cannot disagree
 * with itself about when to stop.
 */
const CATALOG_BACKOFF_MS = [400, 1200];

export class Session {
  register = $state<string>("lv1");
  scene = $state<Scene | null>(null);
  feed = $state<FeedEntry[]>([]);
  /** The run of identical clock ticks the journal currently shows as one. */
  private lastTick: TickRun | null = null;
  busy = $state(false);
  /** Exact command currently waiting on the engine. Presentation may use it
   * to energize only the matching apparatus; `busy` is deliberately broader. */
  activeCommand = $state<string | null>(null);
  engineReady = $state(false);
  /** The engine would not take a language, so its prose is English.
   *
   * Observable rather than merely logged: the native app refused
   * `set_locale` for months and the only evidence was that the journal
   * read English while the buttons around it read German. A test can
   * assert on this; nobody was ever going to notice the absence. */
  localeRefused = $state(false);
  canSolve = $state(false);
  /** Engine identity from hello (GUI-001): "0.0.1 @ abc1234" or null. */
  engineIdentity = $state<string | null>(null);
  /** Codex entries this learner has run to a green check (GUI-053). */
  completedExperiments = $state<ReadonlySet<string>>(new Set());
  /** Guided missions completed through their final engine-backed command. */
  completedMissions = $state<ReadonlySet<string>>(new Set());
  /** Result card held after the lesson overlay closes. Chemistry keeps running. */
  missionDebrief = $state<MissionDebrief | null>(null);
  /** WORLD-006: the last commit that could not be written, held absolute so
   * retrying it is indistinguishable from having written it the first time. */
  private pendingWrite = $state<Record<string, string> | null>(null);

  /**
   * WORLD-003: what this learner can reach, as the ENGINE answers it.
   *
   * Fetched rather than computed, and refreshed whenever an input to the
   * answer changes — the mode, the completed count, a closed case's award,
   * or the active mission's kit. Empty until the engine replies, which
   * callers must treat as "not yet known" rather than as a refusal.
   */
  catalog = $state<CatalogMap>(new Map());

  /**
   * Whether that answer ever arrived — asked separately from what it said,
   * because an empty map is both "still loading" and "never replied".
   *
   * PR #599 stopped the shelf turning the silence into a refusal with a
   * fabricated milestone of zero. It did not touch the reason there was
   * nothing to know: `refreshCatalog` swallowed the failure whole, so a
   * deployment whose engine cannot answer read as permanently "still
   * checking", with nothing in the feed and nothing in any log to say why.
   */
  cabinet = $state<CabinetStatus>("pending");

  /**
   * The ask this answer belongs to.
   *
   * `refreshCatalog` is fired from five places and now sleeps between its
   * attempts, so two asks can be in flight at once — and the older one
   * carries the older completed count and the older mission kit. A late
   * reply from a superseded ask must not overwrite a newer answer, and a
   * superseded ask must not keep retrying or report a failure the current
   * one has already recovered from.
   */
  private catalogAsk = 0;

  /** Whether this failure episode has already been written to the feed, so
   * five callers do not stack five identical notices. Cleared when the
   * cabinet answers again. */
  private cabinetReported = false;

  /** GUI-066: the running quest, engine-evaluated. Claims progress for
   * the panel; nudges arrive as feed cards. */
  quest = $state<{
    id: string;
    title: Record<string, string>;
    goal: Record<string, string>;
    claims: { id: string; title: Record<string, string>; satisfied: boolean }[];
    unknowns: string[];
    complete: boolean;
  } | null>(null);

  /** Begin a quest from its exported spec (the panel fetched it). */
  async startQuest(spec: {
    id: string;
    title: Record<string, string>;
    goal: Record<string, string>;
    claims: { id: string; title: Record<string, string> }[];
    unknowns?: Record<string, string>;
  }): Promise<void> {
    await this.host.questStart(JSON.stringify(spec));
    this.quest = {
      id: spec.id,
      title: spec.title,
      goal: spec.goal,
      claims: spec.claims.map((c) => ({ ...c, satisfied: false })),
      unknowns: Object.keys(spec.unknowns ?? {}),
      complete: false,
    };
    this.feed.push({
      kind: "note",
      text: t("quest started: {title}", {
        title: registerText(spec.title, this.register, i18n.locale, spec.id),
      }),
    });
  }

  async stopQuest(): Promise<void> {
    await this.host.questStop();
    this.quest = null;
  }

  /** Name a sealed unknown; the engine answers, never blocks. */
  async answerUnknown(alias: string, guess: string): Promise<void> {
    try {
      const { outputs, refusal } = await this.host.questAnswer(alias, guess);
      this.applyQuestOutputs(outputs);
      if (refusal !== undefined) {
        // Rendered HERE from the engine's stable id, so a German session
        // reads German. It arrives as a note, not an error: the engine's
        // whole contract for a wrong guess is that it is spoken, never a
        // block, and styling it as a failure said the opposite.
        this.feed.push({ kind: "note", text: this.refusalText(refusal, guess) });
      } else if (outputs.length === 0) {
        this.feed.push({ kind: "note", text: t('"{guess}" — not it yet; look again.', { guess }) });
      }
    } catch (e) {
      this.feed.push({ kind: "error", text: e instanceof Error ? e.message : String(e) });
    }
  }

  /** One place the engine's refusal ids become sentences, in the learner's
   * own language. An id the client does not know yet still says something
   * useful rather than nothing. */
  private refusalText(refusal: AnswerRefusal, guess: string): string {
    if (refusal.refused === "wrong_guess") {
      return t('"{guess}" is not what {alias} hides — the measurements you have already made settle it; look at what they say', {
        guess,
        alias: refusal.alias,
      });
    }
    if (refusal.refused === "unknown_alias") {
      return t('nothing in this investigation seals an unknown called "{alias}"', { alias: refusal.alias });
    }
    return t('"{guess}" — not it yet; look again.', { guess });
  }

  private applyQuestOutputs(outputs: QuestOutput[]): void {
    for (const o of outputs) {
      const text = (o.say ?? o.title)?.[this.register as "lv1" | "lv2" | "lv3"] ?? "";
      if (o.kind === "nudge") {
        this.feed.push({ kind: "nudge", text });
      } else if (o.kind === "claim_satisfied") {
        this.feed.push({ kind: "claim", text });
        if (this.quest) {
          // By id. Comparing titles was recognising a claim by its sentence
          // while its id sat unused in both directions — and two claims
          // sharing a title would have satisfied the wrong one. Prose stays
          // only as the fallback for an engine older than the `claim` field.
          const c = this.quest.claims.find((cl) =>
            o.claim !== undefined
              ? cl.id === o.claim
              : cl.title.lv1 === o.title?.lv1 || cl.title.lv2 === o.title?.lv2,
          );
          if (c) c.satisfied = true;
        }
      } else if (o.kind === "constraint_violated") {
        // Spoken, never blocking (WORLD-004). It reads as a nudge because
        // that is what it is: the mission noticing, not the bench refusing.
        this.feed.push({ kind: "nudge", text });
      } else if (o.kind === "completed") {
        this.feed.push({ kind: "claim", text: t("quest complete: {title}", { title: text }) });
        if (this.quest) this.quest.complete = true;
      }
    }
  }

  /** GUI-064: a titration being replayed at bench pace — the engine
   * already finished; this is the reveal. `delivered` climbs per curve
   * point; components (burette meniscus, drips) read it live. */
  titrationPlayback = $state<{ vessel: number; delivered: number; total: number } | null>(null);
  private playback: Playback | null = null;

  /** Push one transient effect — the same channel recordEffect uses.
   * Paced operational effects carry a moderate fixed magnitude: their
   * intensity is pacing, not an event amount (GUI-059's scaling reads
   * amounts where they exist). */
  private pushEffect(vessel: number, kind: string, magnitude = 0.6): void {
    this.showEffect(vessel, { kind, at: Date.now(), magnitude });
  }

  private showEffect(vessel: number, effect: Effect): void {
    const now = Date.now();
    const movesParticles = effect.kind === "settle" || effect.stir !== undefined;
    const list = (this.vesselEffects[vessel] ?? []).filter((e) =>
      now - e.at < (e.durationMs ?? 4000)
      && !(effect.kind === "foam" && e.kind === "foam")
      && !(movesParticles && (e.kind === "settle" || e.stir !== undefined))
      && !(effect.temperatureFromK !== undefined && e.temperatureFromK !== undefined)
      && !(effect.phase?.bed && e.phase?.bed && e.phase.species === effect.phase.species)
      && !(effect.emulsion && e.emulsion?.material === effect.emulsion.material),
    );
    list.push(effect);
    this.vesselEffects = { ...this.vesselEffects, [vessel]: list };
    this.expireEffect(vessel, effect);
  }

  /**
   * How long the bench would like before another line lands on it, in ms.
   *
   * GUI-128. `runCatalogEntry` paced itself at a flat 420 ms, and every
   * visible effect on this bench outlives that — a burst is drawn for
   * 1800 ms, a foam head for 3000, a bubble ride for 9000. A ten-line
   * script therefore fired ten animations inside four seconds, each wiped
   * by the next before it had drawn. That is the ORIGINAL defect the
   * runner was written to fix ("no pacing, so the animations of ten
   * commands collapsed into one frame"), surviving in the one number
   * nobody had measured against the thing it paces.
   *
   * The bench answers rather than the runner guessing, because the bench
   * is what knows whether the line just submitted put anything on the
   * stage. It reports the remainder of each live effect's OWN window and
   * takes the longest, so:
   *
   *   - a line that started something asks for the rest of the time that
   *     something is drawn for;
   *   - a line that only moved a number asks for nothing, because every
   *     effect is already past its window, and the run stays brisk;
   *   - no effects at all asks for nothing.
   *
   * GUI-132: this used one flat 1400 ms for every kind, which was not a
   * judgement but the absence of one — the windows were numeric literals
   * scattered across `Vessel.svelte` and there was nowhere to look a
   * kind's up. With `EFFECT_WINDOW_MS` there is, so a burst asks for its
   * 1800 ms and a dissolve for its 1400.
   *
   * It does NOT cap itself. The honest answer to "how long is this drawn
   * for" is nine seconds for a bubble ride; how much of that a RUN can
   * afford is the runner's business, and the runner caps it — the same
   * division of labour, kept rather than blurred.
   */
  settleMs(): number {
    const now = Date.now();
    let wanted = 0;
    for (const list of Object.values(this.vesselEffects)) {
      for (const effect of list) {
        // GUI-132: what this effect is actually drawn for, not one flat
        // number for every kind. A burst is 1800 ms and a bubble ride is
        // 9000; pacing both at 1400 was the best that could be done while
        // the windows were literals scattered across `Vessel.svelte` with
        // nowhere to look one up. The engine's own duration still wins
        // wherever it supplies one, exactly as the drawing uses it.
        const window = effect.durationMs ?? effectWindowMs(effect.kind);
        wanted = Math.max(wanted, window - (now - effect.at));
      }
    }
    return Math.max(0, wanted);
  }

  /** Removing an effect is itself reactive. CSS animations therefore stop
   * when their physical playback window ends, without waiting for another command. */
  private expireEffect(vessel: number, effect: Effect): void {
    setTimeout(() => {
      const current = this.vesselEffects[vessel] ?? [];
      if (!current.includes(effect)) return;
      this.vesselEffects = {
        ...this.vesselEffects,
        [vessel]: current.filter((candidate) => candidate !== effect),
      };
    }, (effect.durationMs ?? 4000) + 50);
  }

  /** GUI-064b: pace any multi-step operation's visible effects through
   * the one scheduler (clamped, cancellable, reduced-motion honest). */
  private playOperation(count: number, msPerTick: number, onTick: (i: number) => void): void {
    this.playback?.cancel();
    const reduced =
      typeof matchMedia !== "undefined" &&
      matchMedia("(prefers-reduced-motion: reduce)").matches;
    this.playback = schedule(count, msPerTick, onTick, () => {}, {
      reducedMotion: reduced,
    });
  }

  private startTitrationPlayback(vessel: number, curve: [number, number][]): void {
    this.playback?.cancel();
    const total = curve[curve.length - 1]?.[0] ?? 0;
    this.titrationPlayback = { vessel, delivered: 0, total };
    const reduced =
      typeof matchMedia !== "undefined" &&
      matchMedia("(prefers-reduced-motion: reduce)").matches;
    this.playback = schedule(
      curve.length,
      450,
      (i) => {
        this.titrationPlayback = { vessel, delivered: curve[i]?.[0] ?? 0, total };
        // Each increment drips — the same typed-effect channel as ever.
        this.pushEffect(vessel, "drip", 1);
      },
      () => {
        // Hold the final reading a beat, then clear the overlay state.
        setTimeout(() => (this.titrationPlayback = null), 1200);
      },
      { reducedMotion: reduced },
    );
  }

  /**
   * Bench snapshots keyed by log position: undo/scrub restores in O(1)
   * instead of replaying. A missing key falls back to replay; a key must
   * therefore NEVER outlive the prefix it was taken after — truncation
   * and clear drop the affected entries. Not reactive, not persisted.
   */
  private snapshots = new Map<number, string>();
  private static readonly SNAPSHOT_CAP = 40;

  async readComparisonSnapshot(): Promise<string | null> {
    try {
      return this.snapshots.get(this.position) ?? await this.host.snapshot();
    } catch {
      return null;
    }
  }

  private async takeSnapshot(position: number): Promise<void> {
    try {
      this.snapshots.set(position, await this.host.snapshot());
      // Evict oldest-inserted beyond the cap; replay covers the rest.
      while (this.snapshots.size > Session.SNAPSHOT_CAP) {
        const oldest = this.snapshots.keys().next().value as number;
        this.snapshots.delete(oldest);
      }
    } catch {
      // An engine without snapshots simply keeps the replay path.
    }
  }
  /** Successful chemistry commands, in order — the session's .lab script. */
  commandLog = $state<string[]>([]);
  /** Preserve an unconverted save even if the fresh bench later autosaves. */
  private saveMigrationBlocked = false;
  /**
   * How many of those commands are applied to the bench right now. Undo,
   * redo, and the timeline scrubber all move this one cursor; a new
   * command while the cursor sits mid-history truncates the future.
   */
  position = $state(0);
  /** The lesson being walked, if any. `kit` is the reagent set the lesson
   * itself uses — "what the teacher put out for you" — derived from its
   * own command lines, so it can never drift from the lesson. */
  lesson = $state<{ lesson: Lesson; source: string; cursor: number; kit: string[] } | null>(null);
  private lessonKits = new WeakMap<object, Promise<string[]>>();
  /** An open-ended mission is evaluated from typed engine events instead of
   * advancing through the source .lab commands. The .lab remains its source
   * for narration and core kit; the contract adds alternative valid routes. */
  missionOutcome = $state<{ contract: OutcomeMissionContract; secured: string[] } | null>(null);
  /**
   * A lesson held at the door because the bench is not the bench it was
   * written for. Non-null means the learner has been asked and has not
   * answered yet; no lesson is active while it is set.
   */
  lessonGate = $state<{ name: string; text: string; occupied: boolean } | null>(null);
  /** Log position after the lesson's last own step — the point "return
   * to the script" rewinds to. Free commands past it are the deviation. */
  private lessonBaseline = $state(0);
  /** Feed boundary for the active mission's engine-backed evidence ledger. */
  private lessonFeedStart = $state(0);
  private restoredLessonEvidence = $state<string[]>([]);
  /** The registry, for the shelf. */
  shelf = $state<ShelfItem[]>([]);
  /** Core-generated coverage; null only for an older/degraded host. */
  elementCoverage = $state<ElementCoverageReport | null>(null);
  /**
   * The engine's verb inventory, whole: canonical verb, canonical
   * example, and (I18N) the same line as a learner of the CURRENT
   * language would type it. English wherever the engine has no localised
   * form, which is also what an older host without the field gives us.
   *
   * This used to be `verbExamples`, a flat list of finished lines, which
   * was all a `<datalist>` could use. GUI-112's completion model needs
   * the canonical example as a positional SCHEMA — what may follow this
   * verb at this position — and the canonical verb to recognise an
   * English word the alias layer never rewrote, so the rows are kept as
   * the engine sent them and `completions.ts` reads what it needs.
   */
  grammarRows = $state<GrammarRow[]>([]);
  /** While set, submit() records event keys (tag and tag:species) here —
   * the experiment checker compares them against codex claims. */
  private eventCollector: string[] | null = null;
  /** Vessel the user last selected (0-based id), target of shelf adds. */
  selected = $state<number>(0);
  /** Open inspector content, if any. */
  inspector = $state<{
    vessel: number;
    lines: string[];
    particles?: ParticleCensus;
    particleLines?: string[];
    microscope?: string;
  } | null>(null);
  private inspectorRequest = 0;
  private precipitationEngine: string | null = null;
  private precipitationHistory = $state<Record<number, Precipitation[]>>({});

  private recordPrecipitationReplay(log: string[], steps: ScriptResult["steps"]): void {
    // Replayed reactions supersede observations from an earlier solve of this prefix.
    for (const key of Object.keys(this.precipitationHistory).map(Number)) {
      if (key <= log.length) delete this.precipitationHistory[key];
    }
    let index = 0;
    for (const step of steps) {
      // A comment may have occupied a timeline position without an engine step.
      while (index < log.length && log[index]?.startsWith("#")) index += 1;
      if (index >= log.length) break;
      index += 1;
      const findings = precipitations([step]);
      if (findings.length) this.precipitationHistory[index] = findings;
    }
  }

  get microscopeReaction(): (Precipitation & { position: number }) | null {
    if (!this.inspector?.microscope) return null;
    const { vessel, microscope } = this.inspector;
    for (const key of Object.keys(this.precipitationHistory).reverse()) {
      const position = Number(key);
      if (position > this.position) continue;
      const match = this.precipitationHistory[position]?.find(
        (finding) => finding.vessel === vessel && finding.species === microscope,
      );
      if (match) return { ...match, position };
    }
    return null;
  }
  /**
   * What the bench's shared waste container took last, from the engine's
   * own `Event::Discarded` (the `discard vN` verb).
   *
   * The engine already renders the sentence, and that sentence goes to the
   * feed in the reader's language like every other line. This is the same
   * fact in structured form, so the disposal station can show a receipt
   * for the press the reader just made without parsing prose back out of
   * the feed to find it.
   */
  lastDiscard = $state<DiscardRecord | null>(null);
  /** The most recent balanced equation the engine rendered (GUI-025) —
   * the strip pins it beside the bench at lv2+. */
  lastEquation = $state<string | null>(null);
  /**
   * Every distinct balanced equation this session's own reactions produced,
   * newest first (GUI-095).
   *
   * The balancing drill prefers these over the catalogue's: an equation the
   * learner just made happen on the bench is a better question than one out
   * of a book they have not opened. Bounded, because it is practice
   * material rather than a record — the feed and the notebook are the
   * record, and they keep everything.
   */
  benchEquations = $state<string[]>([]);
  /** The same reaction as an ionic equation, derived by the engine from
   * the solved speciation (GUI-092). Null is the common case and an
   * honest one: no speciation, no ionic claim. */
  lastIonic = $state<NetIonic | null>(null);
  /** The ions the solver left out of the reaction, as one phrase — the
   * half of the lesson the equation itself cannot show. */
  get lastSpectators(): string | null {
    return this.lastIonic ? spectatorPhrase(this.lastIonic) : null;
  }
  /** The same reaction written out in full, spectators and all, where the
   * engine could solve their coefficients and verify the result (GUI-092).
   * Null is a correct answer and the common one: the net line above is the
   * honest fallback, and the shell never assembles one of its own. */
  get lastComplete(): CompleteIonic | null {
    return this.lastIonic ? completeIonic(this.lastIonic) : null;
  }
  /** Compact evidence digest for the latest accepted operation. */
  latestResult = $state<ResultSummary | null>(null);
  private latestAnimation = $state.raw<{ position: number; effects: { vessel: number; effect: Effect }[] } | null>(null);

  private replaySequence = 0;

  get canReplayAnimation(): boolean {
    return !this.busy && this.latestResult !== null && this.latestAnimation?.position === this.position;
  }

  replayLatestAnimation(): number | null {
    const recorded = this.latestAnimation;
    if (!recorded || !this.canReplayAnimation) return null;

    let focus = recorded.effects[0];
    if (!focus) return null;
    let greatestSpill = 0;
    const at = Date.now();
    for (const { vessel, effect } of recorded.effects) {
      const spill = this.scene?.vessels.find((item) => item.id === vessel)?.foam?.overflow_liters ?? 0;
      if (spill > greatestSpill || (spill === 0 && greatestSpill === 0 && effect.magnitude > focus.effect.magnitude)) {
        focus = { vessel, effect };
        greatestSpill = spill;
      }
    }
    const remaining = { ...this.vesselEffects };
    for (const vessel of new Set(recorded.effects.map((entry) => entry.vessel))) {
      const kinds = new Set(recorded.effects.filter((entry) => entry.vessel === vessel).map((entry) => entry.effect.kind));
      remaining[vessel] = (remaining[vessel] ?? []).filter((effect) => !kinds.has(effect.kind));
    }
    this.vesselEffects = remaining;
    const replay = ++this.replaySequence;
    for (const { vessel, effect } of recorded.effects) {
      this.showEffect(vessel, effect.kind === "foam" ? { ...effect, at, foamReplay: replay } : { ...effect, at });
    }
    return focus.vessel;
  }
  /** Routing evidence captured at the card's own step, for its vessel. */
  latestResultProvenance = $state<ProvenanceReport | null>(null);
  /** The last step for the bench-wide provenance command. */
  latestStep = $state<ProvenanceStep | null>(null);
  /**
   * The last routing each vessel was told about.
   *
   * `solution_routed` fires on CHANGE (PROTOCOL.md), so most steps carry
   * no routing at all -- which means the routing STANDS, not that it is
   * missing. Without this the drawer would show a dataset on the one step
   * that changed it and nothing on the nine after, and a reader would
   * read the engine's quietness as an absence of provenance.
   *
   * Cleared with `latestStep` when the bench is replaced or the timeline
   * moves. The engine can announce routing again for the replayed state.
   */
  carriedRouting = $state<CarriedRouting>({});
  /**
   * Transient visual effects per vessel (GUI-026), derived STRICTLY from
   * typed events — an effect never fires without a computed event behind
   * it. Entries age out; the canvas animates what is younger than its
   * animation.
   */
  // Effects are immutable records. Expiration uses the scheduled record's identity.
  vesselEffects = $state.raw<Record<number, Effect[]>>({});
  /** Story-only material dispenses. The engine owns vessel amounts; this
   * ledger owns only what remains on the physical supply shelf. */
  storyStockUsed = $state<Record<string, number>>({});

  /**
   * The provenance of the latest step, narrowed to the vessel the bench is
   * looking at.
   *
   * Always a report, never null: `empty` is the answer to "did the engine
   * record anything", and a caller that wants to hide an affordance asks
   * that rather than getting a null it has to guard everywhere. The drawer
   * itself renders an empty report honestly -- "the bench recorded no
   * routing for this step" is a true sentence and a better one than a
   * missing panel.
   */
  get latestProvenance(): ProvenanceReport {
    return buildProvenance(this.latestStep, {
      vessel: this.selected,
      carried: this.carriedRouting,
    });
  }

  /** Drops the language subscription if the session is reconnected. */
  private stopWatchingLocale: (() => void) | null = null;
  private opening: { savePending: boolean } | null = null;

  constructor(
    private host: EngineHost,
    private storage: StorageLike | null = defaultStorage(),
    private mode: LabMode = "sandbox",
  ) {
    if (mode === "story") this.storyStockUsed = restoreStockUsed(storage);
  }

  async connect(): Promise<void> {
    // A command accepted between hello and restore could become the
    // "saved" session, rolling back later additions when its snapshot
    // arrived. Own the bench until its first scene matches its history.
    if (this.busy) return;
    this.busy = true;
    this.engineReady = false;
    const opening = { savePending: false };
    this.opening = opening;
    try {
      // The locale goes FIRST, before hello and therefore before anything
      // that waits on hello. The engine renders each line as the operation
      // runs, so a locale arriving second leaves the opening lines in
      // English under an otherwise German session. The worker log said it
      // plainly: `run_script` at id 3, `set_locale` at id 4.
      //
      // Awaiting it inside connect after hello was not enough — something
      // reaches the engine without waiting for connect to finish — so it
      // moves ahead of the one call everything does wait for.
      try {
        await this.host.setLocale(i18n.locale);
      } catch (e) {
        // English is a working fallback; a dead session is not — so this
        // still does not throw. But it must not be silent either: this
        // exact catch hid the native app refusing `set_locale` for as long
        // as the engine has had a catalogue, and the iPad rendered English
        // prose under German buttons with nothing anywhere reporting it.
        console.error("the engine refused the locale; rendering English", e);
        this.localeRefused = true;
      }
      // The engine starts at lv2 and the dial at lv1, so until this was sent
      // a first visit read lv2 prose under a header saying lv1. Same place as
      // the locale and for the same reason: it decides what lines SAY. A saved
      // session's own register is applied later, by `restore`.
      try {
        await this.host.setRegister(this.register);
      } catch (e) {
        console.error("the engine refused the opening register", e);
      }
      const hello = await this.host.hello();
      // Match the engine to the interface immediately, and follow it
      // afterwards. Done here rather than in the constructor because it
      // needs a live host; done before the first prose is rendered so the
      // opening lines are not English in a German session.
      // AWAITED, not fired and forgotten. The engine renders each line as
      // the command runs, so a locale still in flight means the opening
      // lines come out English while everything after them is German —
      // which is exactly what the browser gate caught: a German vessel
      // summary above an English journal entry.
      //
      // It still cannot throw: applyEngineLocale swallows its own
      // failures, because a host that cannot switch language should keep
      // rendering English rather than take the session down.
      this.stopWatchingLocale?.();
      this.stopWatchingLocale = i18n.onChange((code) => void this.applyEngineLocale(code));
      this.canSolve = hello.can_solve ?? false;
      this.precipitationEngine = hello.git_rev ?? null;
      if (hello.engine_version) {
        this.engineIdentity = hello.git_rev
          ? `${hello.engine_version} @ ${hello.git_rev}`
          : hello.engine_version;
      }
      this.feed.push({
        kind: "note",
        status: this.canSolve ? "bench-live" : "bench-shipped",
        text: this.canSolve
          ? t("The bench is live: states nobody pre-computed are solved.")
          : t("The bench answers from shipped results only — the live aqueous engine is not attached."),
      });
      // A silently degraded engine hides real failures (salts that never
      // dissolve, colours that never appear). Say WHY, loudly.
      if (!this.canSolve && hello.aqueous_note) {
        this.feed.push({
          kind: "error",
          text: t("the aqueous engine failed to attach: {reason}", { reason: hello.aqueous_note }),
        });
      }
      this.restoreProgress();
      // Progress is restored, so the catalog request can be asked truthfully.
      // Awaited: the cabinet must not render a moment of "nothing available"
      // before the engine has said what is.
      await this.refreshCatalog();
      // Journal rows attach the structured source to its result.
      try {
        await this.host.setAnnounceRouting(false);
      } catch {
        // Older engines only provide their inline narration.
      }
      await this.restore();
      // One patient retry: a slow engine download must degrade to a wait,
      // never to a bench that stays "warming up" forever.
      try {
        this.scene = await this.host.scene();
      } catch {
        await new Promise((r) => setTimeout(r, 2000));
        this.scene = await this.host.scene();
      }
      this.reconcileSelection();
      this.opening = null;
      if (opening.savePending) this.persist();
      this.engineReady = true;
      this.busy = false;
      const species = (await this.host.species()) as ShelfItem[];
      // Everything the engine said, plus defaults for an older one. Listing
      // the fields here twice dropped new ones without a sign: first the
      // hazards, then every fact the shelf's roles are derived from, which
      // left it three groups instead of fourteen.
      this.shelf = species.map((s) => ({
        ...s,
        phase: String(s.phase ?? ""),
        srgb: s.srgb ?? null,
        solution_srgb: s.solution_srgb ?? null,
        flame: s.flame ?? null,
        appearance: s.appearance ?? null,
        hazards: s.hazards ?? [],
        material: s.material === true,
      }));
      try {
        this.elementCoverage = parseElementCoverage(await this.host.elementCoverage());
      } catch {
        // Host upgrades are rolling; formula-derived shelf coverage remains
        // an honest fallback until the new endpoint is available.
        this.elementCoverage = null;
      }
      await this.loadGrammar();
    } catch (e) {
      // A later shelf failure must not unlock an unrelated command.
      if (this.opening === opening) {
        this.opening = null;
        this.busy = false;
      }
      this.feed.push({
        kind: "error",
        text: e instanceof Error ? e.message : String(e),
      });
    }
  }

  /** Preflight the entire history, including commands beyond the current cursor.
   * Recipe names and revisions belong to the engine, never a client alias table. */
  private async migrateSavedLog(log: unknown[]): Promise<string[]> {
    if (log.length === 0) return [];
    const parseLegacy = this.host.parseLegacy;
    if (typeof parseLegacy !== "function") {
      throw new Error(t("the engine cannot safely migrate saved commands"));
    }
    const canonical: string[] = [];
    for (const line of log) {
      if (typeof line !== "string" || !line.trim() || /[\r\n\0]/.test(line)) {
        throw new Error(t("the saved history contains an invalid command"));
      }
      const parsed = await parseLegacy.call(this.host, line);
      if (!parsed || parsed.ok !== true || typeof parsed.canonical !== "string"
        || !parsed.canonical.trim() || /[\r\n\0]/.test(parsed.canonical)) {
        throw new Error(parsed?.error || t("the engine could not migrate a saved command"));
      }
      canonical.push(parsed.canonical);
    }
    return canonical;
  }

  /** Rebuild the bench from the autosaved log — a reloaded tab comes back
   * exactly where it was, by replay, never by trusting a cached scene. */
  private async restore(): Promise<void> {
    const raw = this.storage?.getItem(SAVE_KEY);
    if (!raw) return;
    let validHistory = false;
    try {
      const saved = JSON.parse(raw) as {
        log: string[];
        position: number;
        register: string;
        notes?: { text: string; createdAt: string }[];
        /** v2: the engine snapshot at `position` — one restore() call
         * instead of a replay. Absent in v1 saves; replay covers those. */
        snapshot?: string;
        microscope?: { revision: string; history: Record<number, Precipitation[]> };
        lesson?: SavedLesson;
      };
      if (!Array.isArray(saved.log)) return;
      validHistory = true;
      const notes = Array.isArray(saved.notes)
        ? saved.notes.filter((note) => typeof note?.text === "string" && typeof note?.createdAt === "string")
        : [];
      if (saved.log.length === 0 && notes.length === 0 && !saved.lesson) return;
      let migratedLog: string[];
      try {
        migratedLog = await this.migrateSavedLog(saved.log);
      } catch (error) {
        // A historical command refusal is not a corrupt JSON save. Keep its
        // original bytes and prevent later automatic saves from replacing it.
        this.saveMigrationBlocked = true;
        this.feed.push({
          kind: "error",
          status: "restore-failed",
          text: t("saved session migration failed; the original save is preserved: {reason}. Clear the bench to start a new saved session.", {
            reason: error instanceof Error ? error.message : String(error),
          }),
        });
        return;
      }
      if (saved.register && saved.register !== this.register) {
        await this.host.setRegister(saved.register);
        this.register = saved.register;
      }
      const position = Math.max(0, Math.min(saved.log.length, saved.position ?? saved.log.length));
      let how = t("replayed");
      if (position > 0) {
        // Instant path first; replay stays the fallback AND the
        // definition of correctness (a snapshot restore must be
        // indistinguishable — pinned at the protocol level).
        let instant = false;
        if (saved.snapshot) {
          try {
            await this.host.restore(saved.snapshot);
            instant = true;
            how = t("restored instantly");
            this.snapshots.set(position, saved.snapshot);
            if (this.precipitationEngine && saved.microscope?.revision === this.precipitationEngine) {
              for (const [key, findings] of Object.entries(saved.microscope.history ?? {})) {
                const step = Number(key);
                if (Number.isInteger(step) && step > 0 && step <= migratedLog.length && Array.isArray(findings)) {
                  this.precipitationHistory[step] = findings.filter((finding) =>
                    typeof finding?.species === "string" && Number.isInteger(finding.vessel)
                    && (finding.ionic === null || isNetIonic(finding.ionic))
                  );
                }
              }
            }
          } catch {
            // Stale/incompatible token (engine upgraded): replay.
          }
        }
        if (!instant) {
          const prefix = migratedLog.slice(0, position);
          const replay = await this.host.runScript(prefix.join("\n"));
          this.recordPrecipitationReplay(prefix, replay.steps);
        }
      }
      this.commandLog = migratedLog;
      this.saveMigrationBlocked = false;
      this.position = position;
      this.feed.push({
        kind: "note",
        status: "restored",
        text: t("restored your last session: {count} step(s) {how}", { count: position, how }),
      });
      this.feed.push(...notes.map((note) => ({ kind: "user-note" as const, ...note })));
      if (this.restoreLesson(saved.lesson)) await this.refreshCatalog();
      this.persist();
    } catch (error) {
      if (validHistory) {
        // A runtime refusal after successful parse preflight must not erase a
        // recoverable experiment or leave a partially replayed bench as success.
        this.saveMigrationBlocked = true;
        try { await this.host.reset(); } catch { /* keep the original save */ }
        this.snapshots.clear();
        this.precipitationHistory = {};
        this.commandLog = [];
        this.position = 0;
        this.feed.push({
          kind: "error", status: "restore-failed",
          text: t("saved session could not be restored; the original save is preserved: {reason}. Clear the bench to start a new saved session.", {
            reason: error instanceof Error ? error.message : String(error),
          }),
        });
        return;
      }
      // A corrupt save must never wedge the bench: drop it and start clean.
      this.storage?.removeItem(SAVE_KEY);
      this.feed.push({
        kind: "note",
        status: "restore-failed",
        text: t("could not restore the last session — starting fresh"),
      });
    }
  }

  private restoreLesson(saved: SavedLesson | undefined): boolean {
    if (!saved || typeof saved.name !== "string" || !saved.name || typeof saved.source !== "string"
      || !Number.isInteger(saved.cursor) || saved.cursor < 0
      || !Number.isInteger(saved.baseline) || saved.baseline < 0 || saved.baseline > this.commandLog.length) return false;
    const lesson = parseLesson(saved.name, saved.source);
    if (lesson.steps[saved.cursor]?.kind !== "command") return false;
    const contract = outcomeMissionContract(saved.name);
    const criteria = new Set(contract?.routes.flatMap((route) => route.criteria.map(({ id }) => id)));
    const secured = Array.isArray(saved.secured)
      ? [...new Set(saved.secured.filter((id) => criteria.has(id)))]
      : [];
    if (contract && outcomeComplete(contract, secured)) return false;
    this.lesson = { lesson, source: saved.source, cursor: saved.cursor, kit: [] };
    this.missionOutcome = contract ? { contract, secured } : null;
    this.lessonBaseline = saved.baseline;
    this.lessonFeedStart = this.feed.length;
    this.restoredLessonEvidence = Array.isArray(saved.evidence)
      ? saved.evidence.filter((entry) => typeof entry === "string").slice(-6)
      : [];
    return true;
  }

  private persist(): void {
    if (this.saveMigrationBlocked) return;
    // The journal can still receive a note while the engine starts.
    // Save it alongside the restored history, never over the unread one.
    if (this.opening) {
      this.opening.savePending = true;
      return;
    }
    try {
      this.storage?.setItem(
        SAVE_KEY,
        JSON.stringify({
          log: this.commandLog,
          position: this.position,
          register: this.register,
          notes: this.feed
            .filter((entry) => entry.kind === "user-note")
            .map(({ text, createdAt }) => ({ text, createdAt: createdAt ?? new Date().toISOString() })),
          snapshot: this.snapshots.get(this.position),
          microscope: this.precipitationEngine ? {
            revision: this.precipitationEngine,
            history: this.precipitationHistory,
          } : undefined,
          lesson: this.lesson ? ({
            name: this.lesson.lesson.name,
            source: this.lesson.source,
            cursor: this.lesson.cursor,
            baseline: Math.min(this.lessonBaseline, this.commandLog.length),
            secured: this.missionOutcome?.secured ?? [],
            evidence: this.lessonEvidence,
          } satisfies SavedLesson) : undefined,
        }),
      );
    } catch {
      // Storage full or blocked: the session still works, it just won't survive a reload.
    }
  }

  /** Add a learner-authored observation without pretending it came from the engine. */
  addUserNote(text: string): void {
    const trimmed = text.trim();
    if (!trimmed) return;
    this.feed.push({ kind: "user-note", text: trimmed, createdAt: new Date().toISOString() });
    this.persist();
  }

  /** Notes are identified by their creation time, which is stable in saves and exports. */
  editUserNote(createdAt: string, text: string): void {
    const trimmed = text.trim();
    if (!trimmed) return;
    this.feed = this.feed.map((entry) =>
      entry.kind === "user-note" && entry.createdAt === createdAt
        ? { ...entry, text: trimmed }
        : entry,
    );
    this.persist();
  }

  removeUserNote(createdAt: string): void {
    this.feed = this.feed.filter((entry) =>
      entry.kind !== "user-note" || entry.createdAt !== createdAt,
    );
    this.persist();
  }

  /**
   * Bench state the SHELL holds rather than the session — a deployed
   * apparatus, a clamped burette (App.svelte owns their placement).
   *
   * Registered rather than reached for, because the session must not know
   * what a burette is; it only needs to know that clearing the bench means
   * clearing all of it. Each entry answers whether it is currently holding
   * anything, which is also what makes the Clear control's enabled state
   * honest: a Bunsen burner on the stage with an empty command log is still
   * something to clear.
   */
  private benchExtras: { active: () => boolean; reset: () => void }[] = [];

  /** How many feed entries a just-cleared bench carries — the single
   * "the bench is empty again" note. Compared by count rather than by
   * identity because `$state` hands back proxies, so the note the feed
   * holds is never `===` the object that was put there. */
  private clearedFeedLength = 0;

  /** Register one shell-held piece of bench state. Returns an unregister. */
  registerBenchExtra(extra: { active: () => boolean; reset: () => void }): () => void {
    this.benchExtras.push(extra);
    return () => {
      this.benchExtras = this.benchExtras.filter((item) => item !== extra);
    };
  }

  /**
   * Whether there is anything at all to clear.
   *
   * The Clear button was disabled on an empty command log alone, so a bench
   * carrying a deployed burner and a page of notes — reachable without ever
   * running a command — offered no way to empty it.
   */
  get clearable(): boolean {
    return this.commandLog.length > 0
      || this.feed.length > this.clearedFeedLength
      || this.benchExtras.some((extra) => extra.active());
  }

  /** Empty the bench and forget the session — distinct from jumpTo(0),
   * which keeps the future for redo.
   *
   * "Empty" is meant literally: the engine, the log, the journal, the
   * pinned equations and whatever the shell has standing on the stage. A
   * clear that left the burner deployed and the old observations in the
   * feed was not a clear, it was a reset of the engine with the evidence
   * of the last session still on screen. */
  async clear({ journalNotice = true }: { journalNotice?: boolean } = {}): Promise<void> {
    if (this.busy) return;
    this.busy = true;
    try {
      if (this.quest) await this.stopQuest();
      await this.host.reset();
      this.commandLog = [];
      this.position = 0;
      this.snapshots.clear();
      this.precipitationHistory = {};
      this.storage?.removeItem(SAVE_KEY);
      this.saveMigrationBlocked = false;
      // An effect belongs to the vessel it happened in. A new beaker takes
      // the old one's number, and showed the last one's boiling point.
      this.vesselEffects = {};
      this.scene = await this.host.scene();
      this.selected = this.scene.vessels[0]?.id ?? 0;
      const hadLesson = this.lesson !== null;
      this.lesson = null;
      this.lessonGate = null;
      this.missionOutcome = null;
      this.missionDebrief = null;
      this.restoredLessonEvidence = [];
      this.lessonBaseline = 0;
      this.lessonFeedStart = 0;
      this.playback?.cancel();
      this.playback = null;
      this.titrationPlayback = null;
      this.vesselEffects = {};
      this.closeInspector();
      this.latestResult = null;
      this.latestAnimation = null;
      this.latestResultProvenance = null;
      this.latestStep = null;
      this.carriedRouting = {};
      this.lastEquation = null;
      this.lastIonic = null;
      this.lastDiscard = null;
      this.benchEquations = [];
      for (const extra of this.benchExtras) extra.reset();
      this.feed = journalNotice ? [{ kind: "note", text: t("the bench is empty again") }] : [];
      this.lastTick = null;
      this.clearedFeedLength = this.feed.length;
      if (hadLesson) void this.refreshCatalog();
    } catch (e) {
      this.feed.push({
        kind: "error",
        text: e instanceof Error ? e.message : String(e),
      });
    } finally {
      this.busy = false;
    }
  }

  /** Run one command line — from the command bar or compiled from a
   * gesture. Returns whether the engine accepted it. */
  async submit(line: string, { clock = false } = {}): Promise<boolean> {
    return this.submitCommand(line, undefined, clock);
  }

  private async submitCommand(line: string, onAccepted?: () => void, clock = false): Promise<boolean> {
    const trimmed = line.trim();
    if (!trimmed || this.busy) return false;
    this.busy = true;
    this.inspectorRequest += 1;
    this.activeCommand = trimmed;
    // The echo is replaced once the engine says what it understood — see
    // `canonical` below — so its place in the feed is held from here.
    const echo = this.feed.length;
    this.feed.push({ kind: "command", text: trimmed });
    try {
      if (trimmed.startsWith("register ")) {
        return await this.applyRegister(trimmed.slice("register ".length).trim(), onAccepted);
      }
      // Availability and stock must use the same identities the engine applies.
      // Raw spellings can be aliases or localized ingredient/verb names.
      const parsed = this.mode === "story" ? await this.host.parse(trimmed) : null;
      if (parsed && !parsed.ok) {
        throw new EngineError(parsed.error ?? t("the bench refused this operation"), "refused");
      }
      const supplied = parsed?.ok ? suppliedSpeciesFromOperator(parsed.operator) : suppliedSpecies(trimmed);
      const lesson = this.lesson;
      if (this.mode === "story" && lesson) {
        await this.resolveLessonKit(lesson);
        if (this.lesson !== lesson) {
          throw new EngineError(t("the bench refused this operation"), "refused");
        }
      }
      const stockItem = supplied ? this.shelf.find((item) => item.key === supplied) : undefined;
      const missionSupply = Boolean(supplied && this.lesson?.kit.includes(supplied));
      if (this.mode === "story" && stockItem) {
        // The engine decides what progress has earned; the client asks and
        // obeys. Two deliberate exceptions to obeying:
        //
        // A catalog that has not arrived says NOTHING, and saying nothing
        // must not read as a refusal — a dropped round trip should not lock
        // a learner out of their own shelf.
        //
        // And a mission's own kit is loaned by the client that assembled it,
        // so it is honoured without waiting for the engine to agree. The
        // engine says `loaned` for the same materials when asked; making the
        // gate wait for that round trip would refuse the first tap of a
        // mission the learner has only just accepted.
        const access = this.catalogAccess(stockItem.key);
        if (access !== null && !access.available && !missionSupply) {
          this.feed.push({ kind: "refusal", text: t("That material is not yet available. Accept an investigation that supplies it or complete more missions.") });
          return false;
        }
        if (!missionSupply && stockRemaining(stockItem, this.storyStockUsed) <= 0) {
          this.feed.push({ kind: "refusal", text: t("That bottle is empty. Mission kits still supply required materials, and the stockroom refills after a new discovery.") });
          return false;
        }
      }
      const beforeScene = this.scene;
      const result = await this.host.runScript(trimmed);
      const singleStep = result.steps.length === 1;
      const animation: { vessel: number; effect: Effect }[] = [];
      let latest: { summary: ResultSummary; step: ProvenanceStep; routing: CarriedRouting } | null = null;
      let routing = this.carriedRouting;
      // Multi-line scripts return just one final scene. Advance each vessel's
      // baseline from intermediate reports, never from another glass.
      const previous = clock && singleStep && this.latestAnimation?.position === this.position
        ? this.latestAnimation.effects : [];
      const continuing = new Set<number>();
      const overflow = new Map<number, number>();
      const emptied = new Set<number>();
      for (const step of result.steps) {
        const events = step.events as Array<Record<string, unknown>>;
        for (const event of events) {
          let pulse: Effect["foamPulse"];
          for (const id of clearedFoam(event)) {
            overflow.set(id, 0);
            emptied.add(id);
          }
          if (event.event === "foam_changed") {
            const id = vesselOf(event);
            const standing = beforeScene?.vessels.find((v) => v.id === id)?.foam;
            const before = overflow.get(id) ?? standing?.overflow_liters ?? 0;
            const reported = event.overflow_liters ?? (singleStep
              ? result.scene?.vessels.find((v) => v.id === id)?.foam?.overflow_liters : undefined);
            const after = typeof reported === "number" && Number.isFinite(reported) ? Math.max(0, reported) : before;
            pulse = foamPulse(before, after, id, events, step.operator);
            pulse.id = ++this.replaySequence;
            // The starter can leave a film before the catalyst arrives.
            // Replaying the last dose starts with that same standing head.
            pulse.startHeightCm = emptied.has(id) ? 0 : standing?.height_cm ?? 0;
            // The intermediate empty scene of a script never reaches the
            // renderer. A later, smaller head must still start from zero.
            if (emptied.has(id)) pulse.restart = pulse.id;
            overflow.set(id, after);
            // Dispensing advances one final second to detect that production
            // has stopped. That drainage measurement can arrive before the
            // first bubbles reach the rim. Keep the original impulse and its
            // clock, while the scene supplies the smaller standing volume.
            if (after > 0 && pulse.addedLiters === 0 && !emptied.has(id)
              && previous.some((item) => item.vessel === id && (item.effect.foamPulse?.addedLiters ?? 0) > 0
                && this.vesselEffects[id]?.includes(item.effect))) {
              continuing.add(id);
            }
          }
          const visual = pulse && continuing.has(vesselOf(event)) ? undefined
            : this.recordEffect(event, events, singleStep ? result.scene : null, pulse);
          if (singleStep && visual && (
            ["foam", "vent", "contain", "precipitate", "dissolve", "settle"].includes(visual.effect.kind)
            || visual.effect.stir !== undefined
            || visual.effect.electrolysis !== undefined
            || (visual.effect.centrifuge !== undefined
              && visual.effect.centrifuge.rpm > 0 && visual.effect.centrifuge.seconds > 0)
            || visual.effect.emulsion?.playback !== undefined
            || visual.effect.operation === "pour"
            || visual.effect.operation === "distil"
            || visual.effect.operation === "drain"
            || visual.effect.operation === "extract"
            || (visual.effect.operation === "filter" && (visual.effect.filtrateVolumeL ?? 0) > 0)
            || visual.effect.phase?.bed !== undefined
            || (["condense", "boil", "evaporate", "sublimate", "dehydrate"].includes(visual.effect.kind)
              && (visual.effect.reading ?? 0) > 0)
            || (visual.effect.temperatureFromK !== undefined
              && visual.effect.temperatureK !== undefined
              && Math.abs(visual.effect.temperatureK - visual.effect.temperatureFromK) >= .1
              && result.scene?.vessels.some((vessel) => vessel.id === visual.vessel && (vessel.liquid?.volume_l ?? 0) > 0))
          )) animation.push(visual);
          const incidentEvidence = incidentNotebookEvidence(event);
          if (incidentEvidence) this.feed.push({ kind: "note", text: incidentEvidence });
          if (this.eventCollector) {
            this.eventCollector.push(...codexEventClaims(event));
          }
          if (event?.event === "discarded") {
            // `discard vN` (kerotakis-core::ops::Operator::Discard): the
            // vessel's condensed portions went into the bench's shared
            // waste container. Nothing was destroyed, so the totals are
            // worth keeping — the station shows them back.
            const portions = Array.isArray(event.species) ? event.species : [];
            this.lastDiscard = {
              vessel: Number(event.vessel ?? 0),
              gramsTotal: Number(event.grams_total ?? 0),
              molesTotal: Number(event.moles_total ?? 0),
              species: portions.map((portion) =>
                String((portion as { species?: unknown }).species ?? "")),
              materials: (Array.isArray(event.materials) ? event.materials : []).map(String),
            };
          }
          if (event?.event === "transported") {
            // A transport train: the flow visibly walks the chain, one
            // vessel per tick, for the engine's own step count (capped
            // by the scheduler's clamp).
            const chain = (Array.isArray(event.chain) ? event.chain : []) as number[];
            const steps = Math.max(chain.length, Math.min(Number(event.steps ?? 8), 40));
            if (chain.length > 0) {
              this.playOperation(steps, 150, (i) => {
                this.pushEffect(chain[i % chain.length]!, "swirl");
              });
            }
          }
          if (
            event?.event === "titrated" &&
            Array.isArray((event as { curve?: unknown }).curve) &&
            ((event as { curve: unknown[] }).curve.length > 1)
          ) {
            this.startTitrationPlayback(
              Number(event.vessel ?? 0),
              (event as { curve: [number, number][] }).curve,
            );
          }
          if (event?.event === "safety_veto") {
            this.feed.push({
              kind: "refusal",
              text: String(event.reason ?? t("the bench refused this operation")),
            });
          }
        }
        const questOutputs = (step as { quest?: QuestOutput[] }).quest;
        if (questOutputs && questOutputs.length > 0) {
          this.applyQuestOutputs(questOutputs);
        }
        if (this.missionOutcome) {
          const secured = secureOutcomeEvidence(
            this.missionOutcome.contract,
            this.missionOutcome.secured,
            step.events as Array<Record<string, unknown>>,
          );
          this.missionOutcome = { ...this.missionOutcome, secured };
        }
        let pinnedEquation = false;
        const journalResult = resultFeedEntries(step, t("solver sources"));
        this.feed.push(...journalResult);
        const resultLines = journalResult.map((entry) => entry.text)
          .filter((text) => text && !/^v\d+:$/i.test(text));
        routing = carryRouting(routing, step);
        // A whole-script scene does not establish a temperature change for
        // any of its individual steps. Those steps use their own events.
        const summary = summarizeResult(step.events, resultLines, singleStep ? beforeScene : null,
          singleStep ? result.scene ?? this.scene : null);
        if (summary) latest = { summary, step, routing };
        // GUI-125: the equation comes off the EVENT, never out of the prose.
        // Scraping any line with a `→` pinned the routing announcement and
        // the temperature change onto the REAKTION rail and into the
        // balancing drill's pool — 41 rendered lines carry that arrow and
        // one of them is chemistry. See `benchEquation`.
        //
        // lv1 is the reader's own answer to "should there be an equation
        // here at all": the engine deliberately renders no equation at that
        // register, and the rail follows the register rather than
        // overruling it.
        if (this.register !== "lv1") {
          for (const equation of equationsFromEvents(step.events as unknown[])) {
            this.lastEquation = equation;
            this.rememberEquation(equation);
            pinnedEquation = true;
          }
        }
        // The ionic form (GUI-092, kerotakis-core::ionic): structured, not
        // parsed back out of prose. It is pinned WITH the molecular
        // equation rather than independently — an ionic line left standing
        // under a later reaction's molecular one would be a claim about
        // chemistry that did not happen.
        const stepIonic = latestNetIonic([step]);
        if (pinnedEquation || stepIonic) this.lastIonic = stepIonic;
        // Charts (the CAP-3 contract, kerotakis-core::chart): rendered
        // inline the moment a step object carries them.
        const charts = (step as { charts?: ChartSpec[] }).charts;
        for (const chart of charts ?? []) {
          if (isChartSpec(chart)) {
            this.feed.push({ kind: "chart", text: chart.title, chart });
          }
        }
      }
      if (result.scene) {
        this.scene = result.scene;
        this.reconcileSelection();
      }
      // GUI-140: a second of the live clock adds to the open card, it does
      // not replace it.
      this.latestResult = clock ? carryOn(this.latestResult, latest?.summary ?? null) : latest?.summary ?? null;
      if (latest || !clock) {
        this.latestResultProvenance = latest
          ? buildProvenance(latest.step, { vessel: latest.summary.vessel, carried: latest.routing })
          : null;
        this.latestStep = result.steps.at(-1) ?? null;
      }
      this.carriedRouting = routing;
      // Register lines are session state, not chemistry; everything else
      // that the engine accepted becomes part of the replayable script.
      // A command issued mid-history truncates the undone future first.
      if (this.position < this.commandLog.length) {
        this.commandLog = this.commandLog.slice(0, this.position);
        for (const k of [...this.snapshots.keys()]) {
          if (k > this.position) this.snapshots.delete(k);
        }
        for (const k of Object.keys(this.precipitationHistory).map(Number)) {
          if (k > this.position) delete this.precipitationHistory[k];
        }
      }
      // I18N: what the log keeps is the line the ENGINE understood, always
      // in the canonical English grammar however it was typed. A session
      // typed in German therefore saves, replays, exports and pre-warms as
      // the same script an English learner would have written — the
      // localisation is at the keyboard, and it stops there. The echo is
      // rewritten with it, so a learner sees the canonical form of what
      // they just said rather than having to guess at it.
      const canonical = result.steps.find((step) => step.canonical)?.canonical ?? trimmed;
      if (canonical !== trimmed) this.feed[echo] = { kind: "command", text: canonical };
      this.commandLog.push(canonical);
      this.position = this.commandLog.length;
      // Replay follows the same operation as the open result card. Do not
      // carry unrelated vessel effects or revive a pulse after manual waits.
      for (const item of previous) {
        if (continuing.has(item.vessel) && (item.effect.kind === "foam" || item.effect.kind === "vent")) {
          animation.push(item);
        }
      }
      const visibleAnimation = animation.filter(({ vessel, effect }) => {
        const sceneVessel = this.scene?.vessels.find((item) => item.id === vessel);
        return sceneVessel && (effect.kind !== "foam" || (sceneVessel.foam?.volume_liters ?? 0) > 0);
      });
      this.latestAnimation = (latest || continuing.size > 0) && visibleAnimation.length
        ? { position: this.position, effects: visibleAnimation }
        : null;
      const findings = precipitations(result.steps);
      if (findings.length) this.precipitationHistory[this.position] = findings;
      this.lastTick = collapseTick(this.feed, echo, canonical, this.lastTick, (count) => ({
        kind: "note",
        text: t("↻ same as previous tick ×{count}", { count: String(count) }),
      }));
      const dispensed = result.steps.some((step) =>
        (step.events as Array<Record<string, unknown>>).some(isStoryDispenseEvent));
      if (this.mode === "story" && stockItem && !missionSupply && dispensed) {
        this.storyStockUsed = {
          ...this.storyStockUsed,
          [stockItem.key]: (this.storyStockUsed[stockItem.key] ?? 0) + 1,
        };
        persistStockUsed(this.storage, this.storyStockUsed);
      }
      await this.takeSnapshot(this.position);
      onAccepted?.();
      this.finishOutcomeMissionIfComplete();
      this.persist();
      // The inspected vessel's detail is stale after any step.
      if (this.inspector) await this.refreshInspector();
      return true;
    } catch (e) {
      const refusal = e instanceof EngineError && e.kind === "refused";
      // I18N: printed, never rewritten. The bench names its refusal with a
      // key and the host renders it in this session's locale before it is
      // thrown, so this string is already German on a German bench — and a
      // shell that matched on its English would be a layer only English
      // could pass through. See `EngineError` and `engineText`.
      this.feed.push({
        kind: refusal ? "refusal" : "error",
        text: e instanceof Error ? e.message : String(e),
      });
      return false;
    } finally {
      this.activeCommand = null;
      this.busy = false;
    }
  }

  /**
   * Run a .lab file line by line onto the CURRENT bench — import composes
   * rather than destroys (clear first for a fresh start). Comments and
   * blanks are skipped; the walk stops at the first line the engine
   * rejects, naming it. Every accepted line enters the log, so an import
   * is undoable like anything else.
   */
  async openLab(name: string, script: string, saved?: {
    position: number;
    register: string;
    notes: { text: string; createdAt: string }[];
  }): Promise<void> {
    if (this.busy || !this.host.prepareScript) throw new Error(t("Opening a lab file is unavailable."));
    this.busy = true;
    try {
      const initialRegister = saved?.register ?? this.register;
      const complete = await this.host.prepareScript(saved ? `register ${initialRegister}\n${script}` : script);
      const log: string[] = [];
      const stock = { ...this.storyStockUsed };
      for (const step of complete.steps) {
        const events = step.events as Record<string, unknown>[];
        const failure = events.find(({ event }) => event === "safety_veto" || event === "solver_failed");
        if (failure) {
          const line = step.source_line === undefined ? log.length + 1 : step.source_line - Number(Boolean(saved));
          const reason = typeof failure.reason === "string" ? failure.reason
            : typeof failure.detail === "string" ? failure.detail : t("the bench refused this operation");
          throw new Error(`${name}:${line} — ${reason}`);
        }
        if (!step.canonical) throw new Error(t("The lab file contains a command with no replay form."));
        if (this.mode === "story") {
          const supplied = suppliedSpeciesFromOperator(step.operator);
          const item = this.shelf.find(({ key }) => key === supplied);
          if (item) {
            const access = this.catalogAccess(item.key);
            if (access && (!access.available || access.loaned)) {
              throw new Error(t("That material is not yet available. Accept an investigation that supplies it or complete more missions."));
            }
            if (stockRemaining(item, stock) <= 0) {
              throw new Error(t("That bottle is empty. Mission kits still supply required materials, and the stockroom refills after a new discovery."));
            }
            if (events.some(isStoryDispenseEvent)) stock[item.key] = (stock[item.key] ?? 0) + 1;
          }
        }
        log.push(step.canonical);
      }

      const position = saved?.position ?? log.length;
      if (!Number.isInteger(position) || position < 0 || position > log.length) {
        throw new Error(t("Invalid session file."));
      }
      const active = position === log.length ? complete : await this.host.prepareScript(
        `register ${initialRegister}\n${log.slice(0, position).join("\n")}`,
      );
      await this.host.restore(active.snapshot, active.register);

      this.exitLesson();
      this.lessonGate = null;
      this.missionDebrief = null;
      this.quest = null;
      this.closeInspector();
      this.scene = active.scene;
      this.selected = active.scene.vessels[0]?.id ?? 0;
      this.register = active.register;
      this.commandLog = log;
      this.position = position;
      this.snapshots.clear();
      this.snapshots.set(position, active.snapshot);
      this.latestResult = null;
      this.latestAnimation = null;
      this.latestResultProvenance = null;
      this.latestStep = null;
      this.carriedRouting = {};
      this.lastDiscard = null;
      this.lastEquation = null;
      this.lastIonic = null;
      this.benchEquations = [];
      this.vesselEffects = {};
      this.playback?.cancel();
      this.playback = null;
      this.titrationPlayback = null;
      this.precipitationHistory = {};
      this.recordPrecipitationReplay(log.slice(0, position), active.steps);
      for (const extra of this.benchExtras) extra.reset();
      this.feed = [];
      this.lastTick = null;
      this.clearedFeedLength = 0;
      for (const [index, step] of active.steps.entries()) {
        this.feed.push({ kind: "command", text: log[index]! });
        this.feed.push(...resultFeedEntries(step, t("solver sources")));
        for (const chart of step.charts ?? []) {
          if (isChartSpec(chart)) this.feed.push({ kind: "chart", text: chart.title, chart });
        }
        if (this.register !== "lv1") {
          const equations = equationsFromEvents(step.events);
          for (const equation of equations) this.rememberEquation(equation);
          const equation = equations.at(-1);
          if (equation) this.lastEquation = equation;
          const ionic = latestNetIonic([step]);
          if (equation || ionic) this.lastIonic = ionic;
        }
      }
      for (const note of saved?.notes ?? []) this.feed.push({ kind: "user-note", ...note });
      if (this.mode === "story") {
        this.storyStockUsed = stock;
        persistStockUsed(this.storage, stock);
      }
      this.saveMigrationBlocked = false;
      this.persist();
    } finally {
      this.busy = false;
    }
  }

  async importLab(name: string, text: string): Promise<void> {
    this.feed.push({ kind: "note", text: t("running {name} on this bench", { name }) });
    let lineno = 0;
    for (const raw of text.split("\n")) {
      lineno += 1;
      const line = raw.trim();
      if (!line || line.startsWith("#")) continue;
      if (!(await this.submit(line))) {
        this.feed.push({
          kind: "note",
          text: t("stopped at {name}:{line} — the rest of the file did not run", { name, line: lineno }),
        });
        return;
      }
    }
    this.feed.push({ kind: "note", text: t("{name} finished", { name }) });
  }

  /** Map a typed event onto a transient canvas effect for its vessel:
   * kero1's magnitude pipeline (GUI-059) carries the intensity, with
   * #48's instrument probes grafted in (measured events are readings,
   * not amounts — they get a fixed moderate magnitude). */
  private recordEffect(
    event: Record<string, unknown>,
    step: Record<string, unknown>[],
    after?: Scene | null,
    pulse?: Effect["foamPulse"],
  ): { vessel: number; effect: Effect } | undefined {
    let effect = effectFromEvent(event);
    if (effect && pulse) effect.foamPulse = pulse;
    if (effect?.distillation && !(effect.distillation.cutMoles > 0)) return;
    if (event.event === "gas_evolved" || event.event === "gas_contained") {
      // These gases are drawn at their electrode rather than as an
      // additional plume from the middle of the vessel.
      if (step.some((candidate) => candidate.event === "electrolysed" && vesselOf(candidate) === vesselOf(event)
        && (event.species === candidate.anode_species
          || event.species === (candidate.cathode_species ?? candidate.species)
          || event.species === "H2"))) return;
    }
    if (!effect && event?.event === "measured") {
      const inst = String(event.instrument ?? "");
      const kind =
        inst === "thermometer"
          ? "thermometer"
          : inst === "ph_meter"
            ? "ph_probe"
            : inst === "balance"
              ? "balance"
              : inst === "pressure_gauge"
                ? "pressure_gauge"
                : inst === "volume_meter"
                  ? "volume_meter"
                  : inst === "conductivity_meter"
                    ? "conductivity_meter"
                    : inst === "spectrophotometer"
                      ? "uvvis"
                    : inst === "calorimeter"
                        ? "calorimeter"
                        : inst === "geiger_counter"
                          ? "geiger_counter"
              : null;
      if (kind) {
        const reading = Number(event.value);
        effect = {
          kind,
          at: Date.now(),
          // Long enough to READ. Without it the effect is dropped from the
          // array on the 4 s default, whatever window the vessel draws it in.
          durationMs: INSTRUMENT_READING_MS,
          magnitude: kind === "geiger_counter"
            ? Math.min(1, Math.max(0, Math.log10(Math.max(1, reading)) / 8))
            : 0.6,
          reading,
          unit: String(event.unit ?? ""),
        };
      }
    }
    if (!effect && event?.event === "chromatographed" && Array.isArray(event.peaks)) {
      const bands = event.peaks.flatMap((peak) => {
        if (!peak || typeof peak !== "object") return [];
        const value = peak as Record<string, unknown>;
        return [{
          species: String(value.species ?? "?"),
          retentionTimeS: Number(value.retention_time_s ?? 0),
          widthS: Number(value.width_s ?? 0),
          relativeArea: Number(value.relative_area ?? 0),
          partitionK: Number(value.partition_k ?? 0),
        }];
      });
      effect = {
        kind: "chromatograph",
        at: Date.now(),
        durationMs: 5200,
        magnitude: Math.min(1, 0.35 + bands.length * 0.13),
        bands,
        voidTimeS: Number(event.void_time_s ?? 0),
        plates: Number(event.plates ?? 0),
        outsideMethod: Array.isArray(event.outside_method) ? event.outside_method.map(String) : [],
      };
    }
    if (!effect && event?.event === "observed" && event.appearance && typeof event.appearance === "object") {
      const appearance = event.appearance as Record<string, unknown>;
      const colour = (value: unknown): [number, number, number] | undefined => {
        if (!value || typeof value !== "object") return undefined;
        const rgb = value as Record<string, unknown>;
        return [Number(rgb.r ?? 255), Number(rgb.g ?? 255), Number(rgb.b ?? 255)];
      };
      const deposit = Array.isArray(appearance.deposit) ? appearance.deposit : null;
      effect = {
        kind: "inspect",
        at: Date.now(),
        durationMs: 4500,
        magnitude: Math.max(0.3, Math.min(1, Number(appearance.cloudiness ?? 0) + (deposit ? 0.25 : 0))),
        appearance: {
          liquidRgb: colour(appearance.liquid),
          cloudiness: Number(appearance.cloudiness ?? 0),
          deposit: deposit && deposit.length >= 2 && colour(deposit[1])
            ? { species: String(deposit[0]), rgb: colour(deposit[1])! }
            : undefined,
          bubbling: Boolean(appearance.bubbling),
        },
      };
    }
    if ((effect?.kind === "precipitate" || effect?.kind === "dissolve") && effect.species) {
      // The event says how MUCH; the scene row for the same species says how
      // much room a mole of it takes and what colour it is. Together they
      // size the grains: a mole of a fluffy hydroxide is a bigger pile than
      // a mole of a dense sulfate, and neither of them is grey.
      const vessel = this.scene?.vessels.find((candidate) => candidate.id === Number(event.vessel ?? 0));
      const solid = vessel?.solids.find((candidate) => candidate.species === effect!.species);
      const moles = Math.max(0, effect.reading ?? 0);
      // GUI-099: the shelf carries the engine's own molar volume for every
      // species, so a solid that precipitated and redissolved in the same
      // step — leaving no scene row behind — is still drawn at its own grain
      // size rather than at a typical ionic solid's. The scene row stays
      // first: it is the same registry number reached through this vessel's
      // actual contents.
      const shelfMolarVolume = this.shelf.find(
        (candidate) => candidate.key === effect!.species,
      )?.molar_volume_l_per_mol;
      const molarVolumeLPerMol =
        solid && solid.volume_l !== undefined && solid.moles > 0
          ? solid.volume_l / solid.moles
          : shelfMolarVolume !== undefined && shelfMolarVolume > 0
            ? shelfMolarVolume
            : FALLBACK_MOLAR_VOLUME_L;
      effect = {
        ...effect,
        solid: {
          species: effect.species,
          name: solid?.name ?? effect.species,
          moles,
          molarVolumeLPerMol,
          volumeL: moles * molarVolumeLPerMol,
          colour: solid ? `rgb(${solid.srgb[0]} ${solid.srgb[1]} ${solid.srgb[2]})` : undefined,
        },
      };
    }
    if (effect?.kind === "settle" && effect.settling) {
      const vessel = this.scene?.vessels.find((candidate) => candidate.id === Number(event.vessel ?? 0));
      effect = {
        ...effect,
        settling: {
          ...effect.settling,
          populations: effect.settling.populations.map((population) => {
            const solid = vessel?.solids.find((candidate) => candidate.species === population.species);
            return {
              ...population,
              colour: solid ? `rgb(${solid.srgb[0]} ${solid.srgb[1]} ${solid.srgb[2]})` : undefined,
            };
          }),
        },
      };
    }
    if (effect?.kind === "centrifuge" && effect.centrifuge) {
      const vessel = this.scene?.vessels.find((candidate) => candidate.id === Number(event.vessel ?? 0));
      const liquid = vessel?.liquid;
      effect = {
        ...effect,
        fluidColour: liquid ? `rgb(${liquid.srgb.join(" ")})` : undefined,
        centrifuge: {
          ...effect.centrifuge,
          populations: effect.centrifuge.populations.map((population) => {
            const solid = vessel?.solids.find((candidate) => candidate.species === population.species);
            return {
              ...population,
              colour: solid ? `rgb(${solid.srgb[0]} ${solid.srgb[1]} ${solid.srgb[2]})` : undefined,
              suspendedFraction: solid && Number.isFinite(solid.settled_fraction)
                ? Math.max(0, Math.min(1, 1 - solid.settled_fraction))
                : undefined,
            };
          }),
        },
      };
    }
    if (effect?.kind === "add" && effect.species) {
      // The event names the substance; the shelf knows whether it is poured
      // or tipped, and what it looks like. An unknown bottle shows nothing.
      const item = this.shelf.find((candidate) => candidate.key === effect!.species);
      const phase = item?.phase ?? "";
      const colour = item?.srgb ?? item?.solution_srgb ?? undefined;
      effect = {
        ...effect,
        addition: {
          phase: phase === "solid" ? "solid" : /liquid|aqueous|aq|solution/.test(phase) ? "liquid" : "none",
          ...(colour ? { colour } : {}),
        },
      };
    }
    if (effect?.kind === "swirl" && effect.stir) {
      const id = Number(event.vessel ?? 0);
      const vessel = this.scene?.vessels.find((candidate) => candidate.id === id);
      const afterVessel = after?.vessels.find((candidate) => candidate.id === id);
      const resuspended = effect.stir.resuspendedFraction;
      const solids = (vessel?.solids ?? [])
        .filter((solid) => !solid.metallic && !solid.represented_by_bulk_object)
        .map((solid) => {
          const prior = solid.settled_fraction ?? 1;
          const later = afterVessel?.solids.find((candidate) => candidate.species === solid.species)?.settled_fraction;
          return {
            species: solid.species,
            name: solid.name,
            moles: solid.moles,
            colour: `rgb(${solid.srgb[0]} ${solid.srgb[1]} ${solid.srgb[2]})`,
            liftedFraction: later === undefined ? Math.min(prior, resuspended) : Math.max(0, prior - later),
          };
        })
        .filter((solid) => solid.liftedFraction > 0);
      effect = { ...effect, stir: { ...effect.stir, solids } };
    }
    if (effect?.kind === "evaporate" && event?.event === "evaporated") {
      const srgb = this.scene?.vessels.find((candidate) => candidate.id === Number(event.vessel ?? 0))?.liquid?.srgb;
      if (srgb) effect = { ...effect, fluidColour: `rgb(${srgb[0]} ${srgb[1]} ${srgb[2]})` };
    }
    if (
      effect?.source !== undefined &&
      effect.operation &&
      ["pour", "filter", "drain", "magnet"].includes(effect.operation)
    ) {
      const source = this.scene?.vessels.find((vessel) => vessel.id === effect!.source);
      const [lowerLayer, upperLayer] = effect.operation === "drain" ? source?.layers ?? [] : [];
      const srgb = lowerLayer?.srgb ?? source?.liquid?.srgb;
      if (srgb && effect.operation !== "magnet") effect = { ...effect, fluidColour: `rgb(${srgb[0]} ${srgb[1]} ${srgb[2]})` };
      if (effect.operation === "magnet" && effect.magnetic && source) {
        const attractedKeys = new Set(effect.magnetic.attractedSpecies);
        const attracted = source.solids
          .filter((solid) => attractedKeys.has(solid.species))
          .map((solid) => ({
            species: solid.species,
            name: solid.name,
            moles: solid.moles,
            colour: `rgb(${solid.srgb[0]} ${solid.srgb[1]} ${solid.srgb[2]})`,
          }));
        const attractedMoles = attracted.reduce((sum, solid) => sum + solid.moles, 0);
        effect = {
          ...effect,
          magnitude: attractedMoles > 0
            ? Math.max(.15, Math.min(1, attractedMoles / .1))
            : effect.magnitude,
          magnetic: { ...effect.magnetic, attracted },
        };
      }
      if (effect.operation === "drain" && effect.drain) {
        if (!(effect.drain.moles > 0) || lowerLayer?.species !== effect.drain.solvent
          || !(lowerLayer.volume_l > 0) || !upperLayer || !(upperLayer.volume_l > 0)) return;
        const magnitude = Math.min(1, Math.log1p(lowerLayer.volume_l / .005) / Math.log1p(.5 / .005));
        effect = {
          ...effect,
          magnitude,
          durationMs: 2600 + Math.round(1300 * magnitude),
          drain: {
            ...effect.drain,
            lowerVolumeL: lowerLayer.volume_l,
            upperVolumeL: upperLayer.volume_l,
            lowerColour: `rgb(${lowerLayer.srgb.join(" ")})`,
            upperColour: `rgb(${upperLayer.srgb.join(" ")})`,
          },
        };
      }
      if (effect.operation === "filter") {
        const volume = source?.liquid?.volume_l ?? 0;
        if (!source || !(volume > 0)) return;
        const filterResidue = source.solids
          .filter((solid) => !solid.represented_by_bulk_object)
          .map((solid) => ({
            species: solid.species,
            name: solid.name,
            moles: solid.moles * (1 - Math.max(0, Math.min(1, solid.settled_fraction ?? 0))),
            colour: `rgb(${solid.srgb[0]} ${solid.srgb[1]} ${solid.srgb[2]})`,
          }))
          .filter((solid) => solid.moles > 0);
        const amount = Math.min(1, Math.log1p(volume / .005) / Math.log1p(.5 / .005));
        const previousReceiver = this.scene?.vessels.find((vessel) => vessel.id === effect!.target);
        const nextReceiver = after?.vessels.find((vessel) => vessel.id === effect!.target);
        const filtrateRgb = !previousReceiver?.liquid?.volume_l ? nextReceiver?.liquid?.srgb : undefined;
        effect = {
          ...effect,
          filterResidue,
          filtrateVolumeL: volume,
          fluidColour: filtrateRgb ? `rgb(${filtrateRgb.join(" ")})` : effect.fluidColour,
          magnitude: amount,
          durationMs: 2600 + Math.round(1300 * amount),
        };
      }
    }
    if (!effect) return;
    const vessel = vesselOf(event);
    if (effect.operation === "pour") effect = this.withLiquidBefore(effect);
    if (event.event === "mixed") {
      // Two vessels emptied into a third: two pours, at the engine's shares.
      for (const [id, share] of [[event.a, event.fraction_a], [event.b, event.fraction_b]] as const) {
        const [from, fraction] = [Number(id), Number(share)];
        if (from === effect.target || !(fraction > 0 && fraction <= 1)) continue;
        this.keepEffect(from, this.withLiquidBefore({
          kind: "pour", at: effect.at, magnitude: fraction, acceptedTransferFraction: fraction,
          source: from, target: effect.target, operation: "pour",
        }));
      }
    }
    if (effect.emulsion) {
      const run = effect.emulsion;
      // One clock command can report many substeps. Play the complete
      // before/after transfer once for its material and vessel.
      const eventIndex = step.indexOf(event);
      if (step.some((candidate, index) => index > eventIndex && candidate.event === "emulsion_changed"
        && candidate.material === run.material && vesselOf(candidate) === vessel)) return;
      const before = this.scene?.vessels.find((candidate) => candidate.id === vessel);
      const final = after?.vessels.find((candidate) => candidate.id === vessel);
      const playback = before && final ? emulsionPlayback(before, final, run.material) : undefined;
      if (playback) {
        effect = {
          ...effect,
          durationMs: Math.min(3800, modelledLifetimeMs(playback.elapsedSeconds, 2200)),
          emulsion: { ...run, fromDispersedFraction: before?.emulsion?.dispersed_fraction ?? 0, playback },
        };
      }
    }
    if (effect.electrolysis) {
      const run = effect.electrolysis;
      const gases = new Map<string, number>();
      for (const report of step) {
        if ((report.event !== "gas_evolved" && report.event !== "gas_contained") || vesselOf(report) !== vessel) continue;
        if (typeof report.species !== "string" || typeof report.moles !== "number"
          || !Number.isFinite(report.moles) || report.moles <= 0) continue;
        gases.set(report.species, (gases.get(report.species) ?? 0) + report.moles);
      }
      const gasAt = (species?: string, limit?: number) => {
        if (!species) return undefined;
        const moles = Math.min(gases.get(species) ?? 0, limit ?? Infinity);
        return moles > 0 ? { species, moles } : undefined;
      };
      const cathode = run.cathodeSpecies ?? run.species;
      const scene = after?.vessels.find((candidate) => candidate.id === vessel);
      const solid = scene?.solids.find((item) => item.species === cathode && item.metallic);
      effect = { ...effect, electrolysis: {
        ...run,
        anodeGas: gasAt(run.anodeSpecies, run.anodeMoles),
        cathodeGas: gasAt(cathode, run.cathodeMoles ?? run.productMoles)
          // A plating cell reports any additional hydrogen separately.
          ?? (cathode !== "H2" ? gasAt("H2") : undefined),
        deposit: solid && run.productMoles > 0
          ? { name: solid.name, moles: run.productMoles, colour: `rgb(${solid.srgb.join(" ")})` }
          : undefined,
      } };
    }
    if (effect.phase && (effect.kind === "freeze" || effect.kind === "melt") && after) {
      const beforeVessel = this.scene?.vessels.find((candidate) => candidate.id === vessel);
      const afterVessel = after.vessels.find((candidate) => candidate.id === vessel);
      const phase = effect.phase;
      if (beforeVessel && afterVessel) {
        const findBand = (scene: SceneVessel) => {
          const geom = KINDS[scene.label] ?? KINDS.beaker!;
          const { visible, layers } = solidBed(geom, scene.solids ?? []);
          const index = visible.findIndex((solid) => solid.species === phase.species);
          const layer = layers[index];
          const solid = visible[index];
          return layer && layer.h > 0 && solid ? { layer, solid } : undefined;
        };
        const start = findBand(beforeVessel);
        const finish = findBand(afterVessel);
        const change = (finish?.solid.moles ?? 0) - (start?.solid.moles ?? 0);
        const band = finish ?? start;
        if (band && (effect.kind === "freeze" ? change > 0 : change < 0)) {
          const anchor = band.layer;
          const collapsed = { y: anchor.y + anchor.h, h: 0 };
          effect = {
            ...effect,
            phase: { ...phase, bed: {
              before: start?.layer ?? collapsed,
              after: finish?.layer ?? collapsed,
              colour: `rgb(${band.solid.srgb.join(" ")})`,
            } },
          };
        }
      }
    }
    this.showEffect(vessel, effect);
    return { vessel, effect };
  }

  /** A pour is drawn between two states, and the scene is about to change. */
  private withLiquidBefore(effect: Effect): Effect {
    const find = (id?: number) => this.scene?.vessels.find((candidate) => candidate.id === id);
    const source = liquidState(find(effect.source));
    if (!(source.volumeL > 0)) return effect;
    const top = source.layers[source.layers.length - 1]!.srgb;
    return {
      ...effect,
      fluidColour: effect.fluidColour ?? `rgb(${top[0]} ${top[1]} ${top[2]})`,
      liquidBefore: { source, target: liquidState(find(effect.target)) },
    };
  }

  private keepEffect(vessel: number, effect: Effect): void {
    const now = Date.now();
    const list = (this.vesselEffects[vessel] ?? []).filter((e) => now - e.at < (e.durationMs ?? 4000));
    list.push(effect);
    this.vesselEffects = { ...this.vesselEffects, [vessel]: list };
    this.expireEffect(vessel, effect);
  }

  async setRegister(level: string): Promise<void> {
    if (this.busy) return;
    this.busy = true;
    this.feed.push({ kind: "command", text: `register ${level}` });
    try {
      await this.applyRegister(level);
    } finally {
      this.busy = false;
    }
  }

  /**
   * Keep the ENGINE speaking the interface's language.
   *
   * The engine composes the vessel summary and the journal itself, out of
   * fragments, so translating in the shell cannot reach them — it has to
   * be told. Subscribed rather than called from the switcher, so a future
   * caller of setLocale does not have to know to do this.
   *
   * Failures are swallowed on purpose: a host that cannot switch language
   * should keep rendering English, not break the bench. The worst case is
   * prose in the wrong language, which the learner can see and report; a
   * thrown error here would take the session down.
   */
  private async applyEngineLocale(code: string): Promise<void> {
    try {
      await this.host.setLocale(code);
      if (this.inspector) await this.refreshInspector();
    } catch {
      // English is a working fallback; a dead session is not.
    }
    // The grammar's hints are in the learner's language, so they follow
    // the language rather than the session — a learner who switches to
    // German mid-session must be offered German verbs, not the English
    // ones the bar was built with.
    await this.loadGrammar();
  }

  /** The verb inventory: what `react` accepts, and one example line per
   * verb in the language the engine is currently speaking. */
  private async loadGrammar(): Promise<void> {
    try {
      const grammar = (await this.host.grammar()) as {
        verb: string;
        example?: string;
        typed?: string | null;
        options?: string[];
      }[];
      this.grammarRows = grammar
        .filter((g) => typeof g.example === "string" && g.example.length > 0)
        .map((g) => ({ verb: g.verb, example: g.example!, typed: g.typed ?? null }));
    } catch {
      // An older host without grammar still runs; the picker just hides.
    }
  }

  private async applyRegister(level: string, onAccepted?: () => void): Promise<boolean> {
    try {
      await this.host.setRegister(level);
      this.register = level;
      // `lv1` is a protocol token, not a word. It reached the notebook
      // verbatim, so a German lesson announced "Detailstufe lv1"; the
      // token is translated through the same catalogue as everything
      // else, and falls back to itself for a register a locale has not
      // named yet.
      this.feed.push({ kind: "note", text: t("speaking at {level}", { level: t(level) }) });
      onAccepted?.();
      this.persist();
      if (this.inspector) await this.refreshInspector();
      return true;
    } catch (e) {
      this.feed.push({
        kind: "error",
        text: e instanceof Error ? e.message : String(e),
      });
      return false;
    } finally {
      this.busy = false;
    }
  }

  /**
   * Move the timeline cursor: replay the first `to` commands onto a fresh
   * bench. Undo, redo, and the scrubber are all this one deterministic
   * operation — O(session) engine work, zero client-side chemistry.
   */
  async jumpTo(to: number): Promise<void> {
    const target = Math.max(0, Math.min(this.commandLog.length, Math.floor(to)));
    if (this.busy || target === this.position) return;
    this.busy = true;
    this.inspectorRequest += 1;
    const prefix = this.commandLog.slice(0, target);
    try {
      // O(1) path first: a snapshot taken at this position restores in
      // one call. Replay stays as the fallback and the semantics — a
      // restore must be indistinguishable from replaying the prefix.
      const snap = this.snapshots.get(target);
      if (snap !== undefined) {
        await this.host.restore(snap);
        this.scene = await this.host.scene();
      } else {
        await this.host.reset();
        if (prefix.length > 0) {
          const replay = await this.host.runScript(prefix.join("\n"));
          if (replay.scene) this.scene = replay.scene;
          this.recordPrecipitationReplay(prefix, replay.steps);
        } else {
          this.scene = await this.host.scene();
        }
      }
      this.reconcileSelection();
      const was = this.position;
      this.position = target;
      this.latestResult = null;
      this.latestAnimation = null;
      this.vesselEffects = {};
      this.latestResultProvenance = null;
      // Stepping through history moves to a bench state no single step
      // routed to; a stale routing record read against it would be the
      // corpus classifier's neighbour bug on a screen. The carried routing
      // is dropped with it, for the same reason and not a weaker one: it
      // is the same claim one step further from its evidence.
      this.latestStep = null;
      this.carriedRouting = {};
      this.persist();
      this.feed.push({
        kind: "note",
        text:
          target < was
            ? t("stepped back to {position} of {total}", { position: target, total: this.commandLog.length })
            : t("stepped forward to {position} of {total}", { position: target, total: this.commandLog.length }),
      });
      if (this.inspector) await this.refreshInspector();
    } catch (e) {
      this.feed.push({
        kind: "error",
        text: t("replay failed, the bench may be out of sync — {reason}", {
          reason: e instanceof Error ? e.message : String(e),
        }),
      });
    } finally {
      this.busy = false;
    }
  }

  private async previewTitration(setup: TitrationSetup) {
    const line = buildTitrateLine(setup);
    if (!line) throw new Error(t("Enter valid titration settings."));
    const parsed = await this.host.parse(line);
    if (!parsed.ok || !parsed.operator) throw new Error(parsed.error ?? t("Enter valid titration settings."));
    if (!this.host.previewTitration) throw new Error(t("Titration comparison is unavailable."));
    return this.host.previewTitration(JSON.stringify(parsed.operator));
  }

  async studyTitration(
    setup: Required<TitrationSetup>,
    variable: StudyVariable,
    lower: number,
    upper: number,
    samples: number,
  ): Promise<{ position: number; source: string[]; rows: StudyRow[] }> {
    if (this.busy || !this.host.previewTitration) throw new Error(t("Titration comparison is unavailable."));
    const [min, max] = studyRange(variable);
    if (!Number.isFinite(lower) || !Number.isFinite(upper) || lower < min || upper > max || lower >= upper
      || !Number.isInteger(samples) || samples < 2 || samples > 20) {
      throw new Error(t("Enter valid titration settings."));
    }
    this.busy = true;
    try {
      const rows: StudyRow[] = [];
      const position = this.position;
      const source = this.commandLog.slice(0, position);
      for (let index = 0; index < samples; index += 1) {
        const value = index === samples - 1 ? upper : lower + (upper - lower) * index / (samples - 1);
        const preview = await this.previewTitration({ ...setup, [variable]: value });
        const event = preview.events.find((value) =>
          (value as { event?: string } | null)?.event === "titrated"
        ) as { endpoint_reached?: boolean; total_volume?: number } | undefined;
        const reached = event?.endpoint_reached ?? null;
        const liters = event?.total_volume;
        const endpointMl = reached && typeof liters === "number" && Number.isFinite(liters) ? liters * 1000 : null;
        rows.push({ value, endpointMl, reached });
      }
      return { position, source, rows };
    } finally {
      this.busy = false;
    }
  }

  async compareTitrations(
    setup: Omit<TitrationSetup, "molarity">,
    concentrations: [number, number],
  ): Promise<{ chart: ChartSpec; endpoints: (boolean | null)[] }> {
    if (this.busy || !this.host.previewTitration) throw new Error(t("Titration comparison is unavailable."));
    this.busy = true;
    try {
      const curves = [];
      const endpoints = [];
      for (const molarity of concentrations) {
        const preview = await this.previewTitration({ ...setup, molarity });
        const event = preview.events.find((value) =>
          (value as { event?: string } | null)?.event === "titrated"
        ) as { endpoint_reached?: boolean } | undefined;
        const chart = preview.charts.find((value) => isChartSpec(value) && value.y.label === "pH") as ChartSpec | undefined;
        const curve = chart?.series.find((series) => series.kind === "line");
        if (!chart || !curve) {
          throw new Error(t("The engine returned no pH curve for {concentration} M.", { concentration: molarity }));
        }
        curves.push({ chart, series: { ...curve, name: `${molarity} M` } });
        endpoints.push(event?.endpoint_reached ?? null);
      }
      return {
        chart: { ...curves[0]!.chart, title: t("Titration comparison"), series: curves.map(({ series }) => series) },
        endpoints,
      };
    } finally {
      this.busy = false;
    }
  }

  async undo(): Promise<void> {
    await this.jumpTo(this.position - 1);
  }

  async redo(): Promise<void> {
    await this.jumpTo(this.position + 1);
  }

  /**
   * Record that what follows is being read off a bench that was not empty.
   *
   * The learner is allowed to say "start on this bench as it is" — but a
   * reading taken from a vessel that already held something is not that
   * experiment's reading alone, and the feed is where the numbers are
   * read back. Unsaid, every number after this point is unattributable.
   */
  noteBenchWasNotEmpty(): void {
    this.feed.push({
      kind: "note",
      text: t("running on a bench that was not empty — these readings include whatever was already here."),
    });
  }

  /**
   * Ask for a lesson, and let the bench say whether it can start now.
   *
   * THE DEFECT THIS CLOSES. A lesson is an overlay on the real bench —
   * that part of the original design stands, and it is why deviation and
   * "back on the script" exist. What did not stand is the unspoken second
   * half: every `.lab` in `lessons/` names its glassware absolutely and
   * was written against the bench the engine hands over, one empty vessel.
   * Started on a bench that still held the last lesson's reagents, the
   * electrode lesson poured its water into the sherbet lesson's citric
   * acid and baking soda, then reported that vessel's pH as its own. The
   * chemistry was real; the lesson it was attributed to was not.
   *
   * So the bench is now a precondition, and an unmet precondition is a
   * QUESTION, not a silent wipe. Emptying glassware is a weighed, logged,
   * confirmed act everywhere else in this app — the disposal station, the
   * remove-vessel dialog, `Operator::Discard` — and a lesson start is not
   * the one place allowed to bin the learner's work on its own authority.
   * An already-fresh bench is never asked, so the question only appears
   * when there is something real to lose.
   */
  requestLesson(name: string, text: string): void {
    if (benchDiffersFromFresh(this.scene)) {
      this.lessonGate = { name, text, occupied: benchOccupied(this.scene) };
      return;
    }
    this.startLesson(name, text);
  }

  /**
   * The learner's answer to that question.
   *
   * `"clear"` empties the bench through the same `clear()` the toolbar's
   * confirmed press uses, which writes its own note into the feed — so the
   * emptying is in the record, not behind it. `"keep"` starts the lesson
   * where it stands and says so in the feed, because a reading taken from
   * a bench that already held something has to carry that with it. `null`
   * is a cancel: the bench is untouched and no lesson begins.
   *
   * "Fresh glassware beside it" — the catalogue's third option — is NOT
   * offered here. `canUseFreshVessels` already refuses any script that
   * allocates its own vessels, which is 94 of the 113 lessons, and the
   * renumbering prelude would shift the `#@part.*` prose labels off the
   * steps they annotate. Scoped, not forgotten.
   */
  async resolveLessonGate(decision: "clear" | "keep" | null): Promise<void> {
    const pending = this.lessonGate;
    this.lessonGate = null;
    if (!pending || decision === null) return;
    if (decision === "clear") {
      await this.clear();
      if (benchDiffersFromFresh(this.scene)) {
        // `clear()` declines outright while the bench is busy, and it
        // returns nothing to say so. Starting the lesson anyway would be
        // the original defect with a press of consent in front of it, so
        // the question stays open instead and the learner can ask again.
        this.lessonGate = pending;
        return;
      }
    } else {
      this.noteBenchWasNotEmpty();
    }
    this.startLesson(pending.name, pending.text);
  }

  /** Only engine-parsed lesson ingredients may grant mission supply. */
  private async resolveLessonKit(lesson: NonNullable<Session["lesson"]>): Promise<string[]> {
    let pending = this.lessonKits.get(lesson);
    if (!pending) {
      pending = (async () => {
        const kit = new Set<string>();
        for (const step of lesson.lesson.steps) {
          if (step.kind !== "command") continue;
          const parsed = await this.host.parse(step.line);
          if (this.lesson !== lesson) return [];
          const key = parsed.ok ? kitSpeciesFromOperator(parsed.operator) : null;
          if (key) kit.add(key);
        }
        for (const extra of outcomeMissionContract(lesson.lesson.name)?.extraKit ?? []) {
          const parsed = await this.host.parse(`add v1 ${extra} 1g`);
          if (this.lesson !== lesson) return [];
          const key = parsed.ok ? suppliedSpeciesFromOperator(parsed.operator) : null;
          if (key) kit.add(key);
        }
        return [...kit];
      })();
      this.lessonKits.set(lesson, pending);
    }
    try {
      const kit = await pending;
      if (this.lesson === lesson) lesson.kit = kit;
      return kit;
    } catch (error) {
      this.lessonKits.delete(lesson);
      throw error;
    }
  }

  /** Begin walking a lesson. Reached through `requestLesson`, which is
   * where the bench the lesson needs is settled first. */
  startLesson(name: string, text: string): void {
    this.missionDebrief = null;
    const contract = outcomeMissionContract(name);
    this.missionOutcome = contract ? { contract, secured: [] } : null;
    this.lesson = {
      lesson: parseLesson(name, text),
      source: text,
      cursor: 0,
      kit: [],
    };
    this.lessonBaseline = this.position;
    this.feed.push({ kind: "note", text: t("lesson started: {name}", { name: t(missionTitle(name)) }) });
    this.lessonFeedStart = this.feed.length;
    this.restoredLessonEvidence = [];
    // The mission's kit is part of what the engine is asked, so entering a
    // mission changes the answer: its loaned apparatus appears on the wall.
    void this.refreshCatalog();
    this.advanceLessonNotes();
    this.persist();
  }

  /**
   * How far through the mission the learner is, counted against the route
   * they are closest to finishing rather than every route at once — an
   * alternative solution they did not take must not read as work outstanding.
   */
  get missionProgress(): { done: number; total: number } | null {
    if (!this.missionOutcome) return null;
    const { done, total } = routeProgress(this.missionOutcome.contract, this.missionOutcome.secured);
    return { done, total };
  }

  /** Mission-only results, excluding narration and the commands themselves. */
  get lessonEvidence(): string[] {
    if (!this.lesson) return [];
    const newEvidence = this.feed
      .slice(this.lessonFeedStart)
      .filter((entry) => entry.kind === "line" || entry.kind === "hazard" || entry.kind === "chart")
      .map((entry) => entry.text);
    return [...this.restoredLessonEvidence, ...newEvidence].slice(-6);
  }

  /** Surface consecutive narration, stopping at the next command. */
  private advanceLessonNotes(): void {
    if (!this.lesson) return;
    const { lesson } = this.lesson;
    while (this.lesson.cursor < lesson.steps.length) {
      const step = lesson.steps[this.lesson.cursor]!;
      if (step.kind !== "note") break;
      // Labelled prose answers from `lessons/prose/<code>.toml`; an
      // unlabelled comment takes the path it always took (I18N-9).
      this.feed.push({ kind: "note", text: lessonProse(step.key, step.text) });
      this.lesson.cursor += 1;
    }
    if (this.lesson.cursor >= lesson.steps.length) {
      this.finishMission();
    }
  }

  private finishMission(): void {
    if (!this.lesson) return;
    const name = this.lesson.lesson.name;
    this.feed.push({ kind: "note", text: t("lesson finished: {name}", { name: t(missionTitle(name)) }) });
    const firstCompletion = !this.completedMissions.has(name);
    // Read the route BEFORE the outcome is cleared: which valid solution the
    // learner found is the most interesting thing the debrief can say.
    // Was the case still open before this mission landed? Asked BEFORE the
    // completion is recorded, because afterwards every replay looks like the
    // run that closed it.
    const caseWasOpen = !contaminatedSampleComplete(this.completedMissions);
    const outcome = this.missionOutcome;
    const route =
      outcome && outcome.contract.routes.length > 1
        ? (completedRoute(outcome.contract, outcome.secured)?.label ?? null)
        : null;
    const evidence = this.lessonEvidence;
    this.markMissionDone(name);
    const caseAward =
      caseWasOpen && contaminatedSampleComplete(this.completedMissions)
        ? (caseAwardedTools(this.completedMissions)[0] ?? null)
        : null;
    this.missionDebrief = {
      id: name,
      evidence,
      firstCompletion,
      completedTotal: this.completedMissions.size,
      route,
      caseAward,
    };
    this.lesson = null;
    this.missionOutcome = null;
  }

  private finishOutcomeMissionIfComplete(): void {
    if (!this.missionOutcome || !this.lesson) return;
    if (outcomeComplete(this.missionOutcome.contract, this.missionOutcome.secured)) {
      this.finishMission();
    }
  }

  /** The lesson's next command, shown before it runs. */
  get lessonNextCommand(): string | null {
    if (!this.lesson || this.missionOutcome) return null;
    const step = this.lesson.lesson.steps[this.lesson.cursor];
    return step?.kind === "command" ? step.line : null;
  }

  /** Run the lesson's next command. Deviation is allowed at any time —
   * free commands do not move the lesson cursor. */
  async lessonNext(): Promise<void> {
    const line = this.lessonNextCommand;
    const active = this.lesson;
    if (!line || !active) return;
    await this.submitCommand(line, () => {
      if (this.lesson !== active) return;
      this.lessonBaseline = this.position;
      active.cursor += 1;
      this.advanceLessonNotes();
    });
  }

  /** How far the learner has wandered off the script, in commands. */
  get lessonDeviation(): number {
    if (!this.lesson || this.missionOutcome) return 0;
    return Math.max(0, this.position - this.lessonBaseline);
  }

  /**
   * Rewind the deviation: the bench returns to the exact state after the
   * lesson's last own step (snapshot-fast where cached). The wandering
   * stays in the log's undone future until the next command truncates
   * it — return is an undo, not an erasure.
   */
  async lessonReturn(): Promise<void> {
    if (!this.lesson || this.lessonDeviation === 0) return;
    await this.jumpTo(this.lessonBaseline);
    this.feed.push({ kind: "note", text: t("back on the script.") });
  }

  exitLesson(): void {
    // Leaving gives the loan back; the wall must say so.
    queueMicrotask(() => void this.refreshCatalog());
    if (!this.lesson) return;
    this.feed.push({ kind: "note", text: t("lesson left: {name}", { name: t(missionTitle(this.lesson.lesson.name)) }) });
    this.lesson = null;
    this.missionOutcome = null;
    this.persist();
  }

  closeMissionDebrief(): void {
    this.missionDebrief = null;
  }

  /** Whether this engine can try additions out on a copy (GUI-140). */
  get canSuggest(): boolean {
    return typeof this.host.suggest === "function";
  }

  /** One trial from the engine's menu; the bench does not move. */
  async suggest(vessel: number, index: number): Promise<SuggestReply> {
    return (await this.host.suggest?.(vessel, index)) ?? { done: true, suggestion: null };
  }

  /** Removing a vessel preserves the others' IDs. A restored or replayed
   * bench can therefore start at v2 or lose the current shelf target. */
  private reconcileSelection(): void {
    const vessels = this.scene?.vessels;
    const first = vessels?.[0];
    if (!vessels || !first) return;
    const present = (id: number) => vessels.some((vessel) => vessel.id === id);
    if (!present(this.selected)) this.selected = first.id;
    if (this.inspector && !present(this.inspector.vessel)) this.closeInspector();
  }

  /** Open the register-dependent detail for one vessel. */
  async inspect(vessel: number, microscope?: string): Promise<void> {
    if (this.busy) return;
    this.selected = vessel;
    await this.readInspector(vessel, microscope, false);
  }

  private async refreshInspector(): Promise<void> {
    const detail = this.inspector;
    if (!detail) return;
    if (detail.microscope && !this.scene?.vessels.some((vessel) => vessel.id === detail.vessel)) {
      this.closeInspector();
      return;
    }
    await this.readInspector(detail.vessel, detail.microscope, Boolean(detail.particles || detail.particleLines));
  }

  private async readInspector(vessel: number, microscope: string | undefined, showParticles: boolean): Promise<void> {
    const request = ++this.inspectorRequest;
    try {
      const detail = await this.host.inspect(vessel);
      const particles = showParticles ? await this.host.particles(vessel) : null;
      if (request !== this.inspectorRequest) return;
      this.inspector = {
        vessel,
        lines: detail.rendered,
        microscope,
        particles: particles?.census,
        particleLines: particles && !particles.census ? particles.rendered : undefined,
      };
    } catch (e) {
      if (request !== this.inspectorRequest) return;
      this.feed.push({
        kind: "error",
        text: e instanceof Error ? e.message : String(e),
      });
    }
  }

  async particles(): Promise<void> {
    if (this.busy || !this.inspector) return;
    const { vessel, microscope } = this.inspector;
    await this.readInspector(vessel, microscope, true);
  }

  closeInspector(): void {
    this.inspectorRequest += 1;
    this.inspector = null;
  }

  /** Record a codex entry whose bench run agreed with its claims. */
  markExperimentDone(id: string): void {
    if (this.completedExperiments.has(id)) return;
    const next = new Set(this.completedExperiments);
    next.add(id);
    this.completedExperiments = next;
    try {
      this.storage?.setItem(DONE_KEY, JSON.stringify([...next]));
    } catch {
      // Progress persistence is a convenience, never a requirement.
    }
  }

  /**
   * Record a completed mission, and everything that completion changes,
   * as one transaction.
   *
   * The completion, the replenished stockroom, and any case the mission
   * closes are one fact about the world. Written key by key they are three,
   * and an interrupted write leaves a learner who finished a mission with a
   * spent stockroom and no completion — or a closed case whose instrument
   * never arrived. Storage that can promote a batch does so in one save.
   *
   * Nothing here grants a reward: what a closed case is worth is DERIVED
   * from the completed leads, so replaying a mission cannot claim it twice.
   */
  markMissionDone(id: string): void {
    if (this.completedMissions.has(id)) return;
    const next = new Set(this.completedMissions);
    next.add(id);
    const changes: Record<string, string> = { [MISSION_DONE_KEY]: JSON.stringify([...next]) };
    const replenish = this.mode === "story";
    if (replenish) changes[STORY_STOCK_KEY] = JSON.stringify({});
    this.commit(changes);
    this.completedMissions = next;
    if (replenish) this.storyStockUsed = {};
    void this.refreshCatalog();
  }

  /**
   * Write several keys as one save, and keep what could not be written.
   *
   * WORLD-006. Two properties make an interrupted commit survivable.
   *
   * Changes are ABSOLUTE, never deltas: each value is the complete next
   * state of its key. So replaying a commit is indistinguishable from
   * making it once, and a retry needs no reasoning about what already
   * landed — which is what "retry safely after interruption" has to mean
   * when the interruption is a write that threw halfway.
   *
   * A failed write is REMEMBERED, not swallowed. The change set is held and
   * merged into the next commit, so a learner who finishes two missions
   * through a full quota and then frees space keeps both, rather than
   * silently losing the first. Newer values win the merge, because they are
   * the later truth about the same key.
   *
   * Persistence remains a convenience: a blocked storage costs the visit
   * its record, never its session.
   */
  private commit(changes: Readonly<Record<string, string>>): void {
    const storage = this.storage;
    if (!storage) return;
    const merged = { ...(this.pendingWrite ?? {}), ...changes };
    try {
      if (typeof storage.setItems === "function") {
        storage.setItems(merged);
      } else {
        for (const [key, value] of Object.entries(merged)) storage.setItem(key, value);
      }
      this.pendingWrite = null;
    } catch {
      this.pendingWrite = merged;
    }
  }

  /**
   * Try again to write what a previous commit could not.
   *
   * Safe to call at any time and any number of times: the held change set
   * is absolute, so a redundant retry writes the same bytes. Returns true
   * when nothing is outstanding.
   */
  retryPendingWrite(): boolean {
    if (this.pendingWrite === null) return true;
    this.commit({});
    return this.pendingWrite === null;
  }

  /** True while a completed mission's record has not reached storage.
   * The UI can say so rather than letting a learner believe it is saved. */
  get progressUnsaved(): boolean {
    return this.pendingWrite !== null;
  }

  /**
   * Ask the engine what this learner can reach — patiently, and out loud.
   *
   * Everything the answer depends on is in the request — mode, completed
   * count, the awards a closed case derived, and the active mission's kit —
   * so the response is complete and the client never has to reason about
   * "yes but a mission is lending it". Called whenever one of those changes.
   *
   * A failure leaves the previous answer standing rather than emptying the
   * cabinet: a dropped round trip is not the same as losing your equipment.
   * But it is no longer swallowed. Two things happen instead:
   *
   * **It is retried, a bounded number of times.** See CATALOG_ATTEMPTS.
   * **Then it is said.** A failure in this app is a first-class message —
   * the same shape `connect` already uses for an aqueous engine that would
   * not attach: an `error` entry in the feed, naming the reason, which is
   * the log a diagnostician reads and the notebook export writes out.
   * Silence here is what made a broken deployment indistinguishable from a
   * slow one.
   */
  async refreshCatalog(): Promise<void> {
    const ask = ++this.catalogAsk;
    let reason = "";
    for (let attempt = 1; attempt <= CATALOG_ATTEMPTS; attempt += 1) {
      try {
        const lesson = this.lesson;
        const kit = lesson ? await this.resolveLessonKit(lesson) : [];
        if (ask !== this.catalogAsk) return;
        const request = {
          mode: this.mode,
          completed: this.completedMissions.size,
          awarded: caseAwardedTools(this.completedMissions),
          mission_kit: [...kit, ...(this.missionOutcome?.contract.extraTools ?? [])],
        };
        const response = await this.host.catalog(request);
        // A superseded ask answers with a stale mode and a stale count.
        if (ask !== this.catalogAsk) return;
        this.catalog = catalogMap(response.items);
        this.cabinet = "answered";
        if (this.cabinetReported) {
          this.cabinetReported = false;
          this.feed.push({
            kind: "note",
            status: "cabinet-answered",
            text: t("the supply cabinet answered after all — the shelf is up to date again"),
          });
        }
        return;
      } catch (e) {
        if (ask !== this.catalogAsk) return;
        reason = e instanceof Error ? e.message : String(e);
        if (attempt < CATALOG_ATTEMPTS) {
          await new Promise((resolve) => setTimeout(resolve, CATALOG_BACKOFF_MS[attempt - 1]));
          if (ask !== this.catalogAsk) return;
        }
      }
    }
    this.cabinet = "unanswered";
    if (this.cabinetReported) return;
    this.cabinetReported = true;
    this.feed.push({
      kind: "error",
      status: "cabinet-silent",
      text: t("the supply cabinet did not answer after {attempts} tries: {reason}", {
        attempts: CATALOG_ATTEMPTS,
        reason,
      }),
    });
  }

  /** Which laboratory this session is, for the surfaces that must gate by
   * it. Read-only: the mode is chosen at the door and never changes under
   * a running session. */
  get labMode(): LabMode {
    return this.mode;
  }

  /** What the engine said about one catalog id, or null before it answers. */
  catalogAccess(id: string) {
    return catalogAccess(this.catalog, id);
  }

  /** Load learner progress; called from connect, harmless without storage. */
  restoreProgress(): void {
    this.completedExperiments = this.restoreIds(DONE_KEY);
    this.completedMissions = this.restoreIds(MISSION_DONE_KEY);
  }

  private restoreIds(key: string): ReadonlySet<string> {
    try {
      const raw = this.storage?.getItem(key);
      if (!raw) return new Set();
      const ids = JSON.parse(raw) as unknown;
      return Array.isArray(ids)
        ? new Set(ids.filter((id): id is string => typeof id === "string"))
        : new Set();
    } catch {
      // One corrupt progress blob reads as empty without hiding the other.
      return new Set();
    }
  }

  /** The named-relations catalogue (GUI-027's toolbox drawer). */
  async relations() {
    try {
      return await this.host.relations();
    } catch {
      return [];
    }
  }

  /** Evaluate one named relation; the drawer shows the result verbatim. */
  async calc(name: string, args: string[]) {
    try {
      return await this.host.calc(name, args);
    } catch (e) {
      return { ok: false as const, error: e instanceof Error ? e.message : String(e) };
    }
  }

  /**
   * Keep one of the bench's own equations for the balancing drill.
   *
   * Newest first and capped: this is practice material, not a record. The
   * feed and the notebook are the record and they keep everything, so
   * dropping the twenty-first equation loses nothing a learner can go and
   * look up.
   */
  private rememberEquation(equation: string) {
    if (!/→|⇌/.test(equation)) return;
    this.benchEquations = [
      equation,
      ...this.benchEquations.filter((existing) => existing !== equation),
    ].slice(0, 20);
  }

  /** The balancing exercise for one skeleton (GUI-095) — the question,
   * with no route back to the answer. */
  async balanceExercise(equation: string) {
    try {
      return await this.host.balanceExercise(equation);
    } catch (e) {
      return { ok: false as const, error: e instanceof Error ? e.message : String(e) };
    }
  }

  /** Mark one answer engine-side (GUI-095). */
  async balanceMark(equation: string, answer: number[]) {
    try {
      return await this.host.balanceMark(equation, answer);
    } catch (e) {
      return { ok: false as const, error: e instanceof Error ? e.message : String(e) };
    }
  }

  /** The answer, written out, when the learner asks for it (GUI-095). */
  async balanceReveal(equation: string) {
    try {
      return await this.host.balanceReveal(equation);
    } catch (e) {
      return { ok: false as const, error: e instanceof Error ? e.message : String(e) };
    }
  }

  /**
   * Validate a command line without executing it (GUI-005). Register
   * lines are session grammar, not engine grammar — always valid here.
   */
  async parse(line: string): Promise<{ ok: boolean; error?: string }> {
    const trimmed = line.trim();
    if (!trimmed || trimmed.startsWith("register ") || trimmed.startsWith("#")) {
      return { ok: true };
    }
    try {
      return await this.host.parse(trimmed);
    } catch {
      // A host that cannot parse yet must not paint valid input as wrong.
      return { ok: true };
    }
  }

  /**
   * Start recording the typed event keys `submit()` sees.
   *
   * The catalogue runner owns the walk over a script now — it paces the
   * steps so the stage can be watched, and gets the panel out of the way
   * while it does — so the collection it needs has to be openable from
   * outside. The pair is deliberately narrow: nothing else may read or
   * write the collector.
   */
  beginEventCapture(): void {
    this.eventCollector = [];
  }

  /** Stop recording and hand back what was seen. Idempotent. */
  endEventCapture(): string[] {
    const seen = this.eventCollector ?? [];
    this.eventCollector = null;
    return seen;
  }

  /**
   * Run an experiment's setup script line by line, collecting the typed
   * event keys the engine emits — the material the codex checker compares
   * against. The run is ordinary bench work: it lands in the feed, the
   * log, and undo like anything else.
   *
   * Kept for callers that want the whole script at once and no pacing;
   * the catalogue uses `runCatalogEntry` instead.
   */
  async runExperiment(text: string): Promise<string[]> {
    this.beginEventCapture();
    try {
      for (const raw of text.split("\n")) {
        const line = raw.trim();
        if (!line || line.startsWith("#")) continue;
        if (!(await this.submit(line))) break;
      }
      return this.eventCollector ?? [];
    } finally {
      this.endEventCapture();
    }
  }

  /** Final-state numbers for the checker, from the render model. */
  finalStateForCheck(): { phValues: number[]; temperaturesC: number[] } {
    const vessels = this.scene?.vessels ?? [];
    return {
      phValues: vessels.flatMap((v) =>
        v.badges.filter((b) => b.key === "ph").map((b) => b.value),
      ),
      temperaturesC: vessels.map((v) => v.temperature_k - 273.15),
    };
  }

  /** The session as a .lab script — every session is one. */
  exportLab(): string {
    return this.commandLog.join("\n") + "\n";
  }
}

/** localStorage where the browser allows it; null where it throws
 * (private windows, blocked site data) — the session then simply does
 * not survive a reload, which is a feature loss, not a failure. */
function defaultStorage(): StorageLike | null {
  try {
    if (typeof localStorage !== "undefined") return localStorage;
  } catch {
    // fall through
  }
  return null;
}
