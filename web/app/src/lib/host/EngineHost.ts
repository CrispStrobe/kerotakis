/**
 * The EngineHost protocol, client side (PROTOCOL.md, GUI-001).
 *
 * The UI talks only to this interface. Two hosts implement it: the web
 * WorkerHost (kerotakis-wasm in a module worker) and, later, the native
 * TauriHost. The UI must not be able to tell them apart.
 *
 * On types: per PROTOCOL.md, Rust serde is the source of truth and these
 * are CONSUMER types — they name only the fields this client reads, and
 * every consumer must tolerate fields it does not know. Do not grow them
 * into hand-maintained mirrors of the Rust enums; when a full typing is
 * wanted, generate it from the Rust types instead.
 */

/** One request envelope. `cmd` values are the WEB-002 WorkerCommand tags. */
export interface EngineRequest {
  id: number;
  cmd: string;
  [field: string]: unknown;
}

/** Terminal + streaming response envelopes (WEB-002 WorkerResponse tags). */
export type EngineResponse =
  | { id: number; type: "done"; result_json: string }
  | { id: number; type: "progress"; fraction: number; message: string }
  | { id: number; type: "error"; message: string; kind?: string }
  | { id: number; type: "cancelled" };

/** Scene JSON v1 — the render model (kerotakis-core/src/scene.rs). */
export interface Scene {
  scene: number;
  vessels: SceneVessel[];
  /** BRD-002: the finite bottles on the shelf. Absent — and absent per
   * key — means an unlimited supply, never an empty one. */
  stock?: SceneStockBottle[];
}

/** What is left in one shelf bottle, in the unit the `add` grammar takes
 * ("mol", "g" or "mL"). */
export interface SceneStockBottle {
  key: string;
  remaining: number;
  unit: string;
}

export interface SceneVessel {
  calibrated_wall_j_per_k?: number;
  can_calibrate_wall?: boolean;
  id: number;
  label: string;
  liquid: SceneLiquid | null;
  /** Liquid layers, bottom first; absent/single for a mixed solution. */
  layers?: SceneLayer[];
  solids: SceneSolid[];
  /** Coherent named objects positioned using whole-object bulk density. */
  bulk_objects?: SceneBulkObject[];
  /** Persistent, source-backed protective films on coherent objects. */
  coatings?: SceneCoating[];
  /** Current core-owned oxide bookkeeping; absent on older scene payloads. */
  corrosion?: SceneCorrosion[];
  /** Stored sorbent/sorbate equilibrium split; absent on older scenes. */
  adsorption?: SceneAdsorption[];
  /** Standing neutral-solute split while two immiscible layers coexist. */
  partition?: ScenePartition[];
  /** Prepared coherent objects whose ingredients remain object-owned. */
  material_objects?: SceneMaterialObject[];
  /** Conserved hard-water/fatty-soap aggregate. */
  soap_scum?: SceneSoapScum | null;
  /** Reviewed lemon-juice mark carried by a paper substrate. */
  lemon_paper_mark?: SceneLemonPaperMark | null;
  /** Current borate-crosslinked polymer projection; not a rheology model. */
  gel?: SceneGel | null;
  bubbling: boolean;
  foam?: SceneFoam | null;
  surface_particles?: SceneSurfaceParticles | null;
  surface_colours?: SceneSurfaceColour[];
  emulsion?: SceneEmulsion | null;
  curds?: SceneCurds | null;
  swelling?: SceneSwelling | null;
  chemiluminescence?: SceneChemiluminescence | null;
  /** Additive scene-v1 projection of stored unresolved-substrate progress. */
  enzyme_hydrolysis?: SceneEnzymeHydrolysis[];
  /** Engine-owned persistent electrode state; absent on older scene payloads. */
  electrodes?: SceneElectrode[];
  /** Flattened Headspace tag: open | sealed | pressure_controlled | swept. */
  boundary: string;
  /**
   * GUI-099. Engine-owned headspace, present only where the vessel owns its
   * gas (sealed, pressure-controlled). Additive: an older engine omits both
   * and the stage falls back to `V = nRT/P` off the last event's trapped
   * moles, then to Boyle's law off the scene pressure.
   */
  headspace_volume_l?: number;
  headspace_moles?: number;
  /**
   * Colour of that headspace from cited gas-phase cross sections (Cl2, Br2,
   * I2 vapour, NO2, O3). Absent for an open vessel or only colourless gas;
   * `srgb` is withheld when a present gas has no cited spectrum (`uncited`).
   */
  headspace_colour?: {
    srgb?: [number, number, number];
    path_cm: number;
    gases: string[];
    uncited?: string[];
  };
  /**
   * GUI-099. The plateau this vessel's liquid is actually held at, K — its
   * own pressure and its own dissolved particles already in it, so a vessel
   * SITTING at 350 K under a partial vacuum reads as boiling. Additive: an
   * older engine omits it and the stage falls back to pure water at one
   * atmosphere (`NORMAL_BOILING_K`).
   */
  boiling_point_k?: number;
  /** The other end of the same plateau: where that liquid freezes, K. */
  melting_point_k?: number;
  temperature_k: number;
  pressure_pa: number;
  elapsed_s: number;
  mass_g: number;
  /** The lv1 observation sentence — also the vessel's accessible name. */
  words: string;
  badges: SceneBadge[];
}

export interface SceneElectrode {
  label: string;
  material: string;
  surface_preparation?: string;
  geometric_area_m2: number;
  roughness: number;
  interfacial_potential_v?: number;
  diagnostics?: SceneElectrodeDiagnostics;
  surface_species?: SceneElectrodeSurfaceSpecies[];
  deposits?: SceneElectrodeDeposit[];
}

export interface SceneElectrodeDiagnostics {
  seconds: number;
  balance: {
    electrode_potential_v: number;
    terminal_potential_v: number;
    partial_currents: { reaction_id: string; parameter_record_id?: string; current_density_a_per_m2: number }[];
    net_current_density_a_per_m2: number;
    capacitive_current_density_a_per_m2: number;
    total_current_density_a_per_m2: number;
  };
  interfacial_conditions: {
    reaction_id: string;
    species: string;
    bulk_activity: number;
    surface_activity: number;
    depleted_at_surface: boolean;
    transient?: boolean;
    surface_ph?: number;
  }[];
  applied_parameters: {
    reaction_id: string;
    record_id: string;
    nominal: { model: string; transition_potential_frame?: { kind: string; volts_vs_she?: number } };
    parameter_envelope?: unknown;
    directional_tafel_envelope?: unknown;
    relative_uncertainty?: number;
    uncertainty_note: string;
  }[];
  inventory_limited: boolean;
  boundary?: string;
}

export interface SceneElectrodeSurfaceSpecies {
  reaction_id: string;
  species: string;
  concentration_mol_per_m3: number;
}

export interface SceneElectrodeDeposit {
  species: string;
  moles: number;
  thickness_m?: number;
  coverage_fraction?: number;
}

export interface SceneCorrosion {
  metal: string;
  corroding: boolean;
  metal_in_oxide_moles: number;
  metal_in_oxide_fraction: number;
  words: string;
}

export interface SceneAdsorption {
  sorbent: string;
  sorbate: string;
  held_mg: number;
  still_dissolved_mg: number;
  held_fraction: number;
  loading_mg_per_g?: number | null;
  loading_fraction?: number | null;
  boundary: string;
  provenance: string;
}

export interface ScenePartition {
  species: string;
  lower_solvent: string;
  upper_solvent: string;
  total_moles: number;
  lower_moles: number;
  upper_moles: number;
  fraction_lower: number;
  boundary: string;
  provenance: string;
}

export interface SceneMaterialObject {
  material: string;
  recipe_id: string;
  mass_g: number;
  exchanged_water_moles: number;
  browned_fraction: number;
  /** Additive scene-v1 field; absent when talking to an older host. */
  osmosis?: SceneOsmosis | null;
}

export interface SceneOsmosis {
  /** Signed cumulative modeled transfer; positive is into the object. */
  water_moles: number;
  mass_change_g: number;
  direction: "into_object" | "out_of_object" | "balanced";
  basis: string;
}

export interface SceneSoapScum {
  aggregate_mass_g: number;
  divalent_ion_moles: number;
}

export interface SceneGel {
  polymer: string;
  crosslinker: string;
  gelled_fraction: number;
  polymer_grams: number;
  crosslinker_moles: number;
}

export interface SceneLemonPaperMark {
  dry: boolean;
  browned_fraction: number;
}

export interface SceneFoam {
  trapped_gas_liters: number;
  volume_liters: number;
  height_cm: number;
  overflow_liters: number;
  /** Additive scene-v1 fields; absent when talking to an older host. */
  srgb?: [number, number, number];
  colour_word?: string;
}

export interface SceneSurfaceParticles {
  material: string;
  coverage_fraction: number;
  cleared_fraction: number;
}

export interface SceneSurfaceColour {
  material: string;
  srgb: [number, number, number];
  spread_fraction: number;
  relative_amount: number;
}

export interface SceneEmulsion {
  material: string;
  dispersed_volume_l: number;
  dispersed_fraction: number;
  half_life_seconds: number;
}

export interface SceneCurds {
  material: string;
  formed_fraction: number;
  separation_progress: number;
  solids_mass_g: number;
  srgb: [number, number, number];
}

export interface SceneSwelling {
  dry_polymer_g: number;
  retained_water_g: number;
  swelling_ratio_g_per_g: number;
  capacity_g_per_g: number;
  saturated: boolean;
}

export interface SceneChemiluminescence {
  relative_intensity: number;
  half_life_s: number;
  elapsed_s: number;
  temperature_k: number;
}

export interface SceneEnzymeHydrolysis {
  family: string;
  material: string;
  substrate: string;
  converted_fraction: number;
}

/** One visible liquid layer, bottom first (GUI-058) — the engine's
 * computed phase split, e.g. hexane floating on water. */
export interface SceneLayer {
  species: string;
  name: string;
  volume_l: number;
  srgb: [number, number, number];
  colour_word: string;
}

export interface SceneLiquid {
  volume_l: number;
  /** Optional solvent reference and surface property for animation. */
  water_viscosity_cp?: number;
  surface_tension_n_m?: number;
  srgb: [number, number, number];
  colour_word: string;
  cloudiness: number;
  path_length_cm: number;
  /** GUI-119. Species whose optical contribution the engine could not
   * compute, so `srgb` above is an incomplete colour that knows which part
   * of itself is missing. Absent on an older engine, and omitted when the
   * colour is whole. Never a licence to invent the missing tint. */
  spectral_gaps?: string[];
  /** Known indicator spectra whose pH prerequisite is missing or invalid. */
  optical_ph_gaps?: string[];
  /** Registry English names keyed by the unchanged optical gap IDs. */
  optical_species_names?: Record<string, string>;
}

export interface SceneSolid {
  species: string;
  name: string;
  moles: number;
  /** Pure-solid volume from engine registry mass and density. */
  volume_l?: number;
  srgb: [number, number, number];
  colour_word: string;
  metallic: boolean;
  settled_fraction: number;
  represented_by_bulk_object?: boolean;
}

export interface SceneBulkObject {
  material: string;
  recipe_id: string;
  amount_g: number;
  bulk_density_g_per_ml: number;
  position: "floating" | "sunk" | "dry";
  srgb: [number, number, number];
}

export interface SceneCoating {
  kind: "paint" | "passive_film";
  recipe_id: string;
  host_species: string;
  words: string;
}

export interface SceneBadge {
  key: string;
  value: number;
  confidence: string;
}

/** The submicroscopic census (kerotakis-core/src/particles.rs) — drawn at
 * solved ratios; `source` says whether speciation or inventory backs it. */
export interface ParticleCensus {
  populations: {
    label: string;
    kind: string;
    drawn: number;
    amount: number;
  }[];
  per_glyph: number;
  too_rare: [string, number][];
  source: string;
}

/** One engine-evaluated quest output: a nudge spoken, a claim
 * satisfied, or the quest completed — register texts spelled out. */
/**
 * GUI-095: the balancing exercise — the question, and nothing that answers
 * it (`kerotakis-core::stoich::balance_exercise`).
 *
 * This interface used to be `BalanceReport`, and it carried the solver's
 * `coefficients` and the composition `matrix`. Both are answers: the
 * coefficients are the answer written down, and the matrix is the answer
 * one null space away. A browser is a place where anyone can open the
 * network pane, so neither crosses the wire any more. What is left is what
 * drawing the question needs, plus two facts *about* the answer that give
 * nothing away — `trivial` (every coefficient is 1, so there is nothing to
 * work out and the drill should prefer another) and `family` (several
 * answers are right, which the learner is entitled to know up front).
 *
 * Marking is `balanceMark`; the answer is `balanceReveal`, and asking for
 * it is the learner's decision to make.
 */
export interface BalanceExercise {
  ok: true;
  species: string[];
  reactants: number;
  reversible: boolean;
  trivial: boolean;
  family: boolean;
  /** The question as one line, every coefficient stripped. */
  skeleton: string;
}

/** A skeleton that could not be balanced says why rather than guessing. */
export type BalanceExerciseReply = BalanceExercise | { ok: false; error: string };

/** What a marked answer turned out to be — the engine's verdict, not the
 * client's. Spelled as `kerotakis_core::stoich::Verdict`. */
export type BalanceVerdict = "correct" | "multiple" | "unbalanced" | "incomplete";

/** One row of the composition matrix that does not cancel; `amount` is the
 * signed surplus on the left. */
export interface BalanceMiss {
  element: string;
  amount: number;
}

/** The verdict on one answer, with the detail that makes it teachable. */
export interface BalanceMark {
  ok: true;
  verdict: BalanceVerdict;
  /** What does not cancel, worst first. Empty unless `unbalanced`. */
  misses: BalanceMiss[];
  /** The shared factor, when the answer is a correct multiple. */
  factor: number;
  /** True when the skeleton admits more than one independent reaction. */
  family: boolean;
}

export type BalanceMarkReply = BalanceMark | { ok: false; error: string };

/** The answer, written out — the one reply that gives it up. */
export type BalanceAnswerReply = { ok: true; equation: string } | { ok: false; error: string };

/** WORLD-007: why an answer was not accepted — a stable tag with its
 * parameters, so a German client says it in German. A wrong guess is
 * spoken guidance, never a block, so it arrives as a RESULT rather than
 * as an error carrying an English sentence. */
export type AnswerRefusal =
  | { refused: "wrong_guess"; alias: string; guess: string }
  | { refused: "unknown_alias"; alias: string };

export interface QuestAnswerResult {
  outputs: QuestOutput[];
  refusal?: AnswerRefusal;
}

export interface QuestOutput {
  /** `constraint_violated` (WORLD-004) is said, never blocking: a mission
   * says "not like that" without refusing to let it happen, because a lab
   * that prevents the mistake cannot teach it. */
  kind: "nudge" | "claim_satisfied" | "completed" | "constraint_violated";
  quest: string;
  /** The claim's stable id, on `claim_satisfied`. Optional because an
   * engine built before this field existed does not send it. */
  claim?: string;
  say?: { lv1: string; lv2: string; lv3: string };
  title?: { lv1: string; lv2: string; lv3: string };
}

/** What `step` returns; `run_script` returns one entry per line plus scene. */
export interface StepResult {
  events: unknown[];
  rendered: string[];
  /** Indices in rendered that describe model coverage limits. */
  model_limit_lines?: number[];
  assumptions?: Record<number, string>;
  /** GUI-092: the net ionic equations the step earned, validated on
   * arrival by `ionic.ts` rather than trusted here. */
  ionic?: unknown[];
  /** GUI-052: the step's routing evidence - which solver was asked, in
   * order, and what it answered. Validated on arrival by `provenance.ts`
   * rather than trusted here, and absent from a host built before it
   * existed, which is why the drawer must survive not getting it. */
  routes?: unknown[];
  quest?: QuestOutput[];
  scene?: Scene;
}

export interface ScriptResult {
  steps: {
    operator: unknown;
    source_line?: number;
    /** The line as the engine understood it, always in the canonical
     * English grammar however it was typed (I18N). What the log keeps,
     * so a session typed in German replays on any bench. Absent from an
     * older host, in which case the typed line was already canonical. */
    canonical?: string;
    events: unknown[];
    rendered: string[];
    model_limit_lines?: number[];
    assumptions?: Record<number, string>;
    charts?: unknown[];
    ionic?: unknown[];
    /** GUI-052; see `StepResult.routes`. */
    routes?: unknown[];
    quest?: QuestOutput[];
  }[];
  scene?: Scene;
}

export interface PreparedScript extends ScriptResult {
  snapshot: string;
  register: string;
  scene: Scene;
}

/**
 * A structured engine failure. `refused` is a result, not a fault.
 *
 * I18N: `message` is **already in the session's language**. The bench names
 * its refusal with a key (`error.no-such-vessel` and its siblings in
 * `crates/kerotakis-core/src/bench.rs`) and both hosts render it through
 * the locale they were given, on the way out — the same point and the same
 * catalogue `localize_events` uses for the events of a step that succeeded.
 *
 * So nothing here may translate, match on, or reword it. A shell that
 * recognised English refusal text would be a layer only English can pass
 * through, and it would go quietly wrong the moment the engine's wording
 * changed. A key with no German renders the English at the call site,
 * per key — which is also the debugging signal that one is missing.
 */
export class EngineError extends Error {
  constructor(
    message: string,
    public readonly kind: "parse" | "refused" | "engine" | "internal" = "internal",
  ) {
    super(message);
    this.name = "EngineError";
  }
}

/**
 * What the UI programs against. Methods mirror PROTOCOL.md's command table;
 * everything is asynchronous so worker and native transports are
 * indistinguishable from here.
 */
/** WORLD-003 — one joined answer to "what can this learner reach, and why".
 *
 * Reasons are stable tags with parameters, never prose: the client writes the
 * sentence in its own language from `reason` and `minimum_completed`.
 */
export type CatalogReason =
  | { reason: "sandbox" }
  | { reason: "earned"; minimum_completed: number }
  | { reason: "awarded" }
  | { reason: "loaned" }
  | { reason: "mission_only" }
  | { reason: "locked"; minimum_completed: number };

export type CatalogItem = {
  /** A verb (`filter`), an instrument (`measure:ph`), or a species key. */
  id: string;
  kind: "reagent" | "apparatus" | "instrument";
  minimum_completed: number;
  available: boolean;
  reason: CatalogReason;
};

export type CatalogRequest = {
  mode?: "story" | "sandbox";
  completed?: number;
  /** Ids permanently granted by closed cases. */
  awarded?: string[];
  /** Ids the active mission supplies for its own duration. */
  mission_kit?: string[];
};

export type CatalogResponse = {
  mode: "story" | "sandbox";
  completed: number;
  items: CatalogItem[];
  packs: string[];
};

/** What a bystander would notice (kerotakis-core `suggest::Effect`). */
export type SuggestedEffect = "flame" | "fizz" | "solid" | "colour" | "heat" | "cold";
export interface Suggestion {
  key: string;
  /** The command that does it to the real vessel. */
  line: string;
  effects: SuggestedEffect[];
  /** It takes a minute to show. */
  slow: boolean;
}
export interface SuggestReply {
  done: boolean;
  suggestion: Suggestion | null;
}

export interface EngineHost {
  /** Protocol + engine identity; answerable before any pack loads. */
  hello(): Promise<{
    protocol: number;
    can_solve?: boolean;
    engine_loaded?: boolean;
    load_failure?: string | null;
    aqueous_note?: string | null;
    engine_version?: string;
    git_rev?: string | null;
    registers?: string[];
    /** WEB-003 pack inventory; empty content_hash = built in, not yet
     * independently deliverable. */
    packs?: {
      pack_id: string;
      version: string;
      content_hash: string;
      licence: string;
      required: boolean;
    }[];
  }>;
  step(operatorJson: string): Promise<StepResult>;
  /** A titration from the current timeline position on a detached bench. */
  previewTitration?(operatorJson: string): Promise<{ events: unknown[]; charts: unknown[] }>;
  runScript(script: string): Promise<ScriptResult>;
  prepareScript?(script: string): Promise<PreparedScript>;
  /** Validate one line without executing it (GUI-005). */
  parse(line: string): Promise<{ ok: boolean; operator?: unknown; error?: string; canonical?: string }>;
  /** Resolve saved history against engine-owned historical defaults, without execution.
   * Older hosts may lack this capability; restoration then fails closed. */
  parseLegacy?(line: string): Promise<{ ok: boolean; operator?: unknown; error?: string; canonical?: string }>;
  /** The verb inventory with canonical examples (GUI-029). */
  grammar(): Promise<{ verb: string; example: string; typed?: string | null; options?: string[] }[]>;
  /** WORLD-003: the runtime catalog — availability and its stable reason. */
  catalog(request: CatalogRequest): Promise<CatalogResponse>;

  /** The named-relations catalogue (CAP-5). */
  relations(): Promise<
    {
      name: string;
      equation: string;
      args: string;
      /** What question it answers, and where it stops holding (GUI-087),
       *  and who published it (GUI-096). Optional here because a host from
       *  an older engine build answers without them; the drawer omits the
       *  paragraph rather than rendering an empty one. */
      purpose?: string;
      purpose_de?: string;
      validity?: string;
      validity_de?: string;
      source?: string;
      source_de?: string;
    }[]
  >;
  /** Evaluate a named relation; the result explains itself per register. */
  calc(
    name: string,
    args: string[],
  ): Promise<
    | { ok: true; value: number; unit: string; provenance: string; lv1: string; lv2: string; lv3: string }
    | { ok: false; error: string }
  >;
  /** GUI-095: the balancing exercise for one skeleton — the question,
   * with no route back to the answer. */
  balanceExercise(equation: string): Promise<BalanceExerciseReply>;
  /** GUI-095: mark one answer engine-side. `answer` is one positive
   * integer per species, in the order `balanceExercise` listed them. */
  balanceMark(equation: string, answer: number[]): Promise<BalanceMarkReply>;
  /** GUI-095: the answer, written out, when the learner asks for it. */
  balanceReveal(equation: string): Promise<BalanceAnswerReply>;
  /** Start/stop the engine-evaluated quest (GUI-066); outputs arrive on
   * step results as `quest: QuestOutput[]`. */
  questStart(specJson: string): Promise<void>;
  questStop(): Promise<void>;
  questAnswer(alias: string, guess: string): Promise<QuestAnswerResult>;
  /** DATA-010: load a species pack. Honest counts back; built-ins are
   * never shadowed. */
  loadPack(bytes: Uint8Array): Promise<{ added: number; skipped: number; loaded_total: number }>;
  /** The bench as an opaque restorable token (O(1) undo/scrub). */
  snapshot(): Promise<string>;
  /** Replace the bench with a `snapshot()` token; session state survives. */
  restore(snapshot: string, register?: string): Promise<void>;
  /** GUI-140: try addition `index` of the engine's menu on a copy of the
   * vessel. Optional: a host without it offers no ideas. */
  suggest?(vessel: number, index: number): Promise<SuggestReply>;
  setRegister(level: string): Promise<void>;
  /** The language the ENGINE renders its own prose in (I18N-5).
   *
   * Separate from the interface's locale by necessity: the engine composes
   * the vessel summary and the journal itself, out of fragments, so no
   * amount of translating in the shell can reach them.
   *
   * Cannot fail. An unknown tag falls back to English inside the engine,
   * so there is no error for a host to handle and no reason to make
   * callers handle one. */
  setLocale(code: string): Promise<void>;
  /** GUI-127: announce the aqueous routing in the log, or leave it to the
   * provenance drawer.
   *
   * A different axis from the register, deliberately not folded into it.
   * The routing announcement is a paragraph at lv3 — engine, dataset,
   * activity model and the clause explaining the choice — and on a German
   * bench it was 454 of one step's 550 characters of log. The only way to
   * be rid of it was to leave lv3, giving up every number the reader had
   * turned lv3 on for.
   *
   * Only the PROSE changes. The `solution_routed` event and its provenance
   * still arrive in `events` and `routes`, so the provenance drawer — the
   * surface a reader goes to when they DO want this — answers exactly as
   * before.
   *
   * Cannot fail, like `setLocale`: there is nothing for a caller to
   * handle. An engine that predates it refuses the command by name, which
   * is what `narration` in `hello` is for. */
  setAnnounceRouting(on: boolean): Promise<void>;
  scene(): Promise<Scene>;
  state(): Promise<unknown>;
  species(): Promise<unknown[]>;
  elementCoverage(): Promise<unknown>;
  inspect(vessel: number): Promise<{ rendered: string[] }>;
  particles(vessel: number): Promise<{ census?: ParticleCensus; rendered: string[] }>;
  reset(): Promise<void>;
  dispose(): void;
}

/**
 * Correlates request envelopes with their terminal responses over any
 * postMessage-shaped channel. This is the piece both hosts share and the
 * piece worth unit-testing without a real worker.
 */
export interface MessagePortLike {
  postMessage(data: unknown): void;
  set onmessage(handler: ((ev: { data: unknown }) => void) | null);
}

export class RequestChannel {
  private nextId = 1;
  /** Set once the transport is gone; every later request fails fast. */
  private dead: string | null = null;
  private pending = new Map<
    number,
    {
      resolve: (json: string) => void;
      reject: (err: Error) => void;
      onProgress?: (fraction: number, message: string) => void;
    }
  >();

  constructor(private port: MessagePortLike) {
    port.onmessage = (ev) => this.receive(ev.data);
  }

  request(
    cmd: string,
    fields: Record<string, unknown> = {},
    onProgress?: (fraction: number, message: string) => void,
  ): Promise<string> {
    if (this.dead) return Promise.reject(new EngineError(this.dead, "engine"));
    const id = this.nextId++;
    return new Promise((resolve, reject) => {
      this.pending.set(id, { resolve, reject, onProgress });
      this.port.postMessage({ id, cmd, ...fields } satisfies EngineRequest);
    });
  }

  private receive(data: unknown) {
    const msg = data as EngineResponse;
    if (typeof msg !== "object" || msg === null || typeof msg.id !== "number") return;
    const entry = this.pending.get(msg.id);
    if (!entry) return;
    switch (msg.type) {
      case "progress":
        entry.onProgress?.(msg.fraction, msg.message);
        return; // not terminal
      case "done":
        this.pending.delete(msg.id);
        entry.resolve(msg.result_json);
        return;
      case "error":
        this.pending.delete(msg.id);
        entry.reject(
          new EngineError(msg.message, (msg.kind as EngineError["kind"]) ?? "internal"),
        );
        return;
      case "cancelled":
        this.pending.delete(msg.id);
        entry.reject(new EngineError("cancelled", "internal"));
        return;
    }
  }

  /** The transport is gone: fail everything in flight AND everything that
   * comes later, with the same honest reason. */
  abandon(reason: string) {
    this.dead = reason;
    for (const [, entry] of this.pending) {
      entry.reject(new EngineError(reason, "engine"));
    }
    this.pending.clear();
  }
}
