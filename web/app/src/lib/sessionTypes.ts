/**
 * Shared protocol types, register constants, and storage helpers for `Session`.
 * Re-exported from `session.svelte.ts` so callers keep a single import surface.
 */
import type { ChartSpec } from "./chart";
import type { ProvenanceReport } from "./provenance";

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

/** localStorage where the browser allows it; null where it throws
 * (private windows, blocked site data) — the session then simply does
 * not survive a reload, which is a feature loss, not a failure. */
export function defaultStorage(): StorageLike | null {
  try {
    if (typeof localStorage !== "undefined") return localStorage;
  } catch {
    // fall through
  }
  return null;
}
