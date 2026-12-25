import type { Scene } from "./host/EngineHost";
import { phaseKind } from "./magnitudes";

export type ResultQuantity = {
  label: string;
  value: number;
  unit: string;
};

/**
 * The engine's confidence vocabulary (`ops.rs::Confidence`), spelled the way
 * the wire spells it. GUI-023 fixes one visual encoding for these five in
 * `app.css`, keyed off `data-confidence`, so anything carrying one of these
 * strings into the DOM is encoded without the component choosing a style.
 */
export type ResultConfidence =
  | "computed"
  | "modeled"
  | "template_match"
  | "curated"
  | "unknown";

/** Before → after for one vessel, with how strongly the engine stands behind it. */
export type ResultTemperature = {
  beforeK: number;
  afterK: number;
  deltaK: number;
  confidence: ResultConfidence;
};

/** A hazard the safety screen raised while this command ran. */
export type ResultSafety = {
  severity: string;
  hazard: string;
  realWorld: string;
};

export type ResultSummary = {
  /** The engine event the card is about, and the substance it names. */
  event: string;
  subject?: string;
  /** What the bench did, in the engine's own vocabulary. Always present. */
  kind: string;
  /**
   * GUI-091's class badge: the REACTION class, and only where an exact
   * event tag names one.
   *
   * Absent — never guessed — for everything else. Most of what a bench does
   * is not a reaction: stirring, weighing, transferring and settling all
   * produce a perfectly good `kind`, and none of them has a reaction class.
   * Calling those "unknown" would be as wrong as inventing a class for them;
   * the honest answer is that the question does not arise, so the badge
   * simply is not drawn.
   */
  reactionClass?: string;
  vessel?: number;
  equation?: string;
  /** The left-hand side of the engine's own balanced equation, one chip each. */
  reactants: string[];
  observation?: string;
  temperature?: ResultTemperature;
  /** Retained for callers that only want the magnitude. */
  temperatureDeltaK?: number;
  quantities: ResultQuantity[];
  boundary?: string;
  provenance?: string;
  /** The concept note: why nothing happened, or what the model did not couple. */
  note?: string;
  safety?: ResultSafety;
  modelLimits?: string[];
  phaseAmountWithheld?: boolean;
};

type EngineEvent = Record<string, unknown>;

const CLASSIFICATIONS: Record<string, string> = {
  precipitated: "precipitation",
  plated: "metal plating",
  electrolysed: "electrolysis",
  gas_evolved: "gas evolution",
  gas_absorbed: "gas absorption",
  gas_contained: "gas formation",
  distilled: "distillation",
  filtered: "filtration",
  drained: "phase separation",
  extracted: "phase separation",
  chromatographed: "chromatography",
  measured: "measurement",
  temperature_changed: "temperature change",
  energy_transferred: "energy transfer",
  heat_of_mixing: "heat of mixing",
  stirred: "mixing",
  mixed: "mixing",
  transported: "transport",
  gravity_settled: "settling",
  centrifuged: "centrifugation",
  ground: "grinding",
  irradiated: "irradiation",
  org_reacted: "reaction",
  decayed: "radioactive decay",
  burst: "vessel failure",
  layers_formed: "phase separation",
  layers_united: "mixing",
  emulsion_changed: "emulsification",
  dissolved: "dissolution",
  dissolved_in_solvent: "dissolution",
  transferred: "transfer",
  discarded: "disposal",
  added: "addition",
  material_added: "addition",
  observed: "observation",
  inert: "no reaction",
  inert_in_solvent: "no reaction",
};

/**
 * The subset of those tags that name a REACTION class (GUI-091).
 *
 * Deliberately a second, smaller table rather than a flag on the first one,
 * because the two answer different questions. `CLASSIFICATIONS` says what
 * the bench did — and "mixing", "measurement", "transfer" and "settling"
 * are perfectly true answers to that. None of them is a reaction, so none
 * of them earns the class badge. The roadmap's rule is that the badge is
 * *absent* rather than guessed when the classification is not clean, and a
 * table that only lists clean cases is how that rule is enforced rather
 * than merely intended: adding a tag here is a deliberate claim that the
 * engine has classified a reaction.
 */
const REACTION_CLASSES: Record<string, string> = {
  precipitated: "precipitation",
  plated: "metal plating",
  electrolysed: "electrolysis",
  gas_evolved: "gas evolution",
  gas_absorbed: "gas absorption",
  gas_contained: "gas formation",
  org_reacted: "reaction",
  decayed: "radioactive decay",
  dissolved: "dissolution",
  dissolved_in_solvent: "dissolution",
  // "Nothing reacted" is a classification, and a confident one: the engine
  // evaluated the pair and found no reaction. It is not an absence of an
  // answer, so it belongs here.
  inert: "no reaction",
  inert_in_solvent: "no reaction",
};

const PRIORITY = [
  "burst", "org_reacted", "electrolysed", "precipitated", "plated",
  "gas_evolved", "gas_absorbed", "gas_contained", "distilled", "filtered", "drained", "extracted",
  "chromatographed", "layers_formed", "layers_united", "emulsion_changed", "decayed", "heat_of_mixing",
  "measured", "state_changed", "temperature_changed", "energy_transferred", "centrifuged",
  "stirred", "mixed", "transported", "gravity_settled", "ground", "irradiated", "dissolved", "dissolved_in_solvent",
  // Below every reaction and every reading, above "added": a disposal is
  // the last thing that happened to the vessel, but it is never the
  // interesting thing that happened in the step.
  "transferred", "discarded", "added", "material_added", "observed", "inert", "inert_in_solvent",
];

function number(event: EngineEvent, key: string): number | undefined {
  const value = event[key];
  return typeof value === "number" && Number.isFinite(value) ? value : undefined;
}

function eventVessel(event: EngineEvent): number | undefined {
  for (const key of ["vessel", "into", "receiver", "to", "from"]) {
    const value = number(event, key);
    if (value !== undefined) return value;
  }
  return undefined;
}

/**
 * Every event in the step that reports the SAME quantity about the SAME
 * thing as the winning one.
 *
 * The solver runs in passes, and a step that forms one gas commonly emits
 * `gas_contained` once per pass: the German bench's feed read "0,0090 mol
 * CO₂ gebildet" and then "0,0033 mol CO₂ gebildet", while the card above it
 * showed 0,003284 mol — one of the two, presented as the answer. Neither
 * number was wrong and the card was not either, exactly; it just answered a
 * different question than the one its label ("amount") asks.
 *
 * Same event tag, same species, same vessel is the whole rule. It is
 * deliberately narrow: two passes at one gas in one vessel are one
 * quantity, whereas CO₂ in v1 and O₂ in v2 are two and adding them would
 * be arithmetic about nothing.
 */
function sameQuantityEvents(
  events: EngineEvent[],
  event: EngineEvent,
  vessel?: number,
): EngineEvent[] {
  const species = event.species;
  return events.filter((item) =>
    item.event === event.event
    && item.species === species
    && (vessel === undefined || eventVessel(item) === undefined || eventVessel(item) === vessel));
}

/** The quantity in the unit a person would say it in, at the engine's own
 * steps: "1.37 µmol", not "0.000001366 mol". */
export function legible(quantity: ResultQuantity): ResultQuantity {
  const size = Math.abs(quantity.value);
  if (quantity.unit !== "mol" || size === 0 || size >= 0.01) return quantity;
  return size >= 1e-3
    ? { ...quantity, value: quantity.value * 1e3, unit: "mmol" }
    : { ...quantity, value: quantity.value * 1e6, unit: "µmol" };
}

function quantities(
  event: EngineEvent,
  events: EngineEvent[] = [event],
  vessel?: number,
): ResultQuantity[] {
  const values: ResultQuantity[] = [];
  const siblings = sameQuantityEvents(events, event, vessel);
  const push = (label: string, key: string, unit: string, scale = 1) => {
    const value = number(event, key);
    if (value !== undefined) values.push({ label, value: value * scale, unit });
  };
  /** An extensive quantity: what the step produced in total, over its passes. */
  const total = (label: string, key: string, unit: string, scale = 1) => {
    if (number(event, key) === undefined) return;
    const sum = siblings.reduce((carried, item) => carried + (number(item, key) ?? 0), 0);
    values.push({ label, value: sum * scale, unit });
  };
  total("amount", "moles", "mol");
  total("mass", "grams", "g");
  push("energy", "delivered_j", "kJ", 0.001);
  if (!values.some((value) => value.label === "energy")) push("energy", "joules", "kJ", 0.001);
  push("speed", "rpm", "rpm");
  push("duration", "seconds", "s");
  push("voltage", "volts", "V");
  push("charge", "coulombs", "C");
  push("activity", "activity_bq", "Bq");
  push("resuspended", "resuspended_fraction", "%", 100);
  push("source A", "fraction_a", "%", 100);
  push("source B", "fraction_b", "%", 100);
  push("transferred", "fraction", "%", 100);
  const measured = number(event, "value");
  if (measured !== undefined && typeof event.unit === "string") {
    values.push({ label: "reading", value: measured, unit: event.unit });
  }
  return values.slice(0, 3);
}

function boundary(event: EngineEvent): string | undefined {
  if (event.event === "stirred" && event.rate_coupled === false) {
    return "suspension changed; reaction rates are not yet coupled";
  }
  if (event.event === "irradiated" && event.photolysis_coupled === false) {
    return "light was applied; photolysis is not yet coupled";
  }
  if (event.event === "energy_transferred" && event.time_coupled === false) {
    return "the heat was delivered; the time it would take is not yet coupled";
  }
  return undefined;
}

function provenance(event: EngineEvent): string | undefined {
  if (typeof event.provenance === "string" && event.provenance.trim()) {
    return event.provenance.trim();
  }
  if (event.provenance && typeof event.provenance === "object" && !Array.isArray(event.provenance)) {
    const record = event.provenance as Record<string, unknown>;
    const parts = [record.engine, record.dataset, record.model, record.source]
      .filter((part): part is string => typeof part === "string" && part.trim().length > 0);
    return parts.length > 0 ? parts.join(" · ") : undefined;
  }
  return undefined;
}

/**
 * GUI-090's concept note, taken from the event stream rather than authored.
 *
 * Three events carry a sentence that explains the chemistry rather than
 * reporting it: `inert.why` says why nothing happened, `org_reacted.boundary`
 * says what the organic template did and did not claim, and
 * `safety_veto.reason` says why the bench declined. All three are engine
 * prose, already localized on the way out, so they are shown verbatim — and
 * where none of them is present the card carries no note rather than an
 * authored one.
 */
function conceptNote(events: EngineEvent[], event: EngineEvent): string | undefined {
  const own = event.event === "inert" || event.event === "inert_in_solvent"
    ? event.why
    : event.event === "org_reacted"
      ? event.boundary
      : undefined;
  if (typeof own === "string" && own.trim().length > 0) return own.trim();
  for (let index = events.length - 1; index >= 0; index -= 1) {
    const candidate = events[index];
    if (candidate?.event === "safety_veto" && typeof candidate.reason === "string") {
      return candidate.reason.trim() || undefined;
    }
  }
  return undefined;
}

/**
 * The safety note, where L0 raised one for this command.
 *
 * `hazard_warning` always precedes the chemistry it warns about, so a card
 * that omits it shows the outcome of an operation without the warning that
 * came with it. The most severe warning wins; ties go to the last one.
 */
function safetyNote(events: EngineEvent[]): ResultSafety | undefined {
  let best: ResultSafety | undefined;
  let bestRank = -1;
  for (const event of events) {
    if (event.event !== "hazard_warning") continue;
    const hazard = typeof event.hazard === "string" ? event.hazard : "";
    const realWorld = typeof event.real_world === "string" ? event.real_world : "";
    if (hazard === "" && realWorld === "") continue;
    const severity = typeof event.severity === "string" ? event.severity : "";
    const rank = severity === "danger" ? 2 : severity === "caution" ? 1 : 0;
    if (rank >= bestRank) {
      bestRank = rank;
      best = { severity, hazard, realWorld };
    }
  }
  return best;
}

/**
 * The reactant chips: the left-hand side of the equation the engine wrote.
 *
 * Nothing is looked up and nothing is guessed — a balanced equation already
 * names its reactants, so splitting its arrow is a projection rather than a
 * second source of truth. Stoichiometric coefficients belong to the equation
 * on the line above, so a chip carries the species alone; the phase and state
 * marks the engine writes (`↓`, `↑`) are dropped for the same reason.
 */
export function reactantsOf(equation: string | undefined): string[] {
  if (!equation) return [];
  const [left] = equation.split(/⇌|⟶|→|<=>|=>|->|⇄|↔/);
  if (left === undefined || left === equation) return [];
  // A SPACED plus, because a bare one is also the charge on `Ag+` — the
  // same rule `stoich.rs` splits sides by, for the same reason.
  return left
    .split(" + ")
    .map((term) => term.trim().replace(/^\d+(?:[.,]\d+)?\s+/, "").replace(/[↓↑]/g, "").trim())
    .filter((term) => term.length > 0 && term.length <= 40);
}

/**
 * The equation this command produced, from wherever in the stream it is.
 *
 * Only four event variants carry one (`reaction_occurred`, `org_reacted`,
 * `decayed`, `cell_voltage`), and none of them is usually the event that
 * wins the priority list: a curated precipitation emits `reaction_occurred`
 * with the equation *beside* `precipitated` with the observation. Looking
 * only at the winner is why the card showed no equation for the commonest
 * reaction there is. Still one step's output, still no second engine call.
 */
function equationOf(
  events: EngineEvent[],
  event: EngineEvent,
  vessel?: number,
): string | undefined {
  const own = typeof event.equation === "string" ? event.equation.trim() : "";
  if (own.length > 0) return own;
  for (let index = events.length - 1; index >= 0; index -= 1) {
    const candidate = events[index];
    if (!candidate || typeof candidate.equation !== "string") continue;
    const text = candidate.equation.trim();
    if (text.length === 0) continue;
    const where = eventVessel(candidate);
    if (vessel === undefined || where === undefined || where === vessel) return text;
  }
  return undefined;
}

/**
 * How strongly the engine stands behind the before → after temperature.
 *
 * `temperature_changed` is the engine reporting the two numbers itself, so it
 * is `computed`. `heat_of_mixing` is a UNIFAC-derived excess enthalpy — a
 * model with fitted parameters, verified pair by pair (`hmix.rs`) — so it is
 * `modeled` even though the arithmetic afterwards is exact. Everything else
 * is the difference between two scenes the solver produced, which is
 * `computed` for the same reason a scene badge is.
 */
function temperatureConfidence(events: EngineEvent[], vessel?: number): ResultConfidence {
  const forVessel = (event: EngineEvent) =>
    vessel === undefined || eventVessel(event) === undefined || eventVessel(event) === vessel;
  if (events.some((event) => event.event === "temperature_changed" && forVessel(event))) {
    return "computed";
  }
  if (events.some((event) => event.event === "heat_of_mixing" && forVessel(event))) {
    return "modeled";
  }
  return "computed";
}

/**
 * The events that only ever REPORT a number the feed has already printed.
 *
 * A `measure v2 thermometer` writes one line — "v2 Thermometer: 21,81 °C" —
 * and that line is the record. The card above it used to repeat the same
 * number under a MESSWERT label, add a sentence about where it came from,
 * and hang two export buttons off it, for every reading a learner ever
 * takes. Three tellings of one number is not a summary of it.
 */
const READING_ONLY_EVENTS = new Set(["measured", "observed"]);

/**
 * Whether the summary says anything the reading itself does not.
 *
 * Deliberately a positive list of things worth a card rather than a guess
 * at "interesting": a reaction the engine classified, an equation it wrote,
 * a temperature that moved, a hazard it raised, a boundary it declared, a
 * concept note it attached, or a quantity that is not the reading — a
 * titration that reports a volume AND a pH has computed something beyond
 * what it read off the probe, and keeps its card.
 */
function saysMoreThanTheReading(summary: ResultSummary): boolean {
  return Boolean(
    summary.reactionClass
    || summary.equation
    || summary.temperature
    || summary.safety
    || summary.modelLimits?.length
    || summary.boundary
    || summary.note,
  ) || summary.quantities.some((quantity) => quantity.label !== "reading");
}

function phaseName(event: EngineEvent): string | undefined {
  if (event.event !== "state_changed") return undefined;
  const phase = phaseKind(String(event.from ?? ""), String(event.to ?? ""),
    typeof event.kind === "string" ? event.kind : undefined);
  if (phase === "freeze") return "freezing";
  if (phase === "melt") return "melting";
  if (phase === "boil") return "boiling";
  if (phase === "condense") return "condensation";
}

function significantEvent(events: EngineEvent[]): EngineEvent | undefined {
  for (const kind of PRIORITY) {
    for (let index = events.length - 1; index >= 0; index -= 1) {
      const event = events[index];
      if (event?.event === kind && (kind !== "state_changed" || phaseName(event))) return event;
    }
  }
  return undefined;
}

/**
 * The last thing said. A closing "gets colder" is only the last leg of a
 * temperature the card states in full, and can point the other way, so those
 * lines are passed over while another remains.
 */
function observation(rendered: string[], equation?: string, closing = 0): string | undefined {
  const said = rendered.filter((line) => line?.trim());
  const kept = closing < said.length ? said.slice(0, said.length - closing) : said;
  for (let index = kept.length - 1; index >= 0; index -= 1) {
    const line = kept[index]!;
    const text = line.trim();
    if (text.length > 0 && text !== equation && !/^(?:.+\s)?(?:→|⇌)(?:\s.+)?$/.test(text)) {
      return text;
    }
  }
  return undefined;
}

function closingTemperatures(events: EngineEvent[]): number {
  let count = 0;
  while (count < events.length && events[events.length - 1 - count]!.event === "temperature_changed") count += 1;
  return count;
}

/** Build a truthful UI digest from one accepted engine command. */
export function summarizeResult(
  events: unknown[],
  rendered: string[],
  before: Scene | null,
  after: Scene | null,
): ResultSummary | null {
  const typed = events.filter(
    (event): event is EngineEvent => Boolean(event && typeof event === "object" && !Array.isArray(event)),
  );
  const event = significantEvent(typed);
  if (!event || typeof event.event !== "string") return null;

  const vessel = eventVessel(event);
  const limits = typed.filter((item) => item.event === "not_yet_modeled"
    && (vessel === undefined || eventVessel(item) === vessel));
  const modelLimits = [...new Set(limits.flatMap((item) =>
    typeof item.what === "string" && item.what.trim() ? [item.what.trim()] : [],
  ))];
  const phaseAmountWithheld = ["precipitated", "dissolved"].includes(event.event)
    && limits.some((item) => item.cause === "model-boundary");
  // Only `org_reacted`, `reaction_occurred`, `decayed` and `cell_voltage`
  // carry an equation, and the significant event is usually one of the
  // observations *beside* them (a precipitate, a gas). So the equation is
  // taken from the whole accepted command rather than from the one event
  // that won the priority list — still one step's output, still no new call.
  const equation = equationOf(typed, event, vessel);
  // `temperature_changed` reports the pair itself; otherwise the two scenes
  // the command was computed between hold it.
  // One command can warm and then cool a vessel: the row is the net of it.
  const reported = typed.filter(
    (item) => item.event === "temperature_changed"
      && (vessel === undefined || eventVessel(item) === vessel)
      && number(item, "from") !== undefined
      && number(item, "to") !== undefined,
  );
  const beforeTemperature = reported.length > 0
    ? number(reported[0]!, "from")
    : before?.vessels.find((item) => item.id === vessel)?.temperature_k;
  const afterTemperature = reported.length > 0
    ? number(reported[reported.length - 1]!, "to")
    : after?.vessels.find((item) => item.id === vessel)?.temperature_k;
  const temperatureDeltaK = beforeTemperature !== undefined && afterTemperature !== undefined
    ? afterTemperature - beforeTemperature
    : undefined;
  const moved = temperatureDeltaK !== undefined && Math.abs(temperatureDeltaK) >= 0.05;
  const separating = event.event === "emulsion_changed"
    && (number(event, "from_dispersed_fraction") ?? 0) > (number(event, "to_dispersed_fraction") ?? 0);

  const summary: ResultSummary = {
    event: event.event,
    subject: typeof event.species === "string" ? event.species : undefined,
    kind: separating ? "phase separation" : phaseName(event) ?? CLASSIFICATIONS[event.event] ?? event.event.replaceAll("_", " "),
    reactionClass: REACTION_CLASSES[event.event],
    vessel,
    equation,
    reactants: reactantsOf(equation),
    observation: phaseAmountWithheld ? undefined : observation(rendered, equation, moved ? closingTemperatures(typed) : 0),
    temperature: moved
      ? {
        beforeK: beforeTemperature!,
        afterK: afterTemperature!,
        deltaK: temperatureDeltaK!,
        confidence: temperatureConfidence(typed, vessel),
      }
      : undefined,
    temperatureDeltaK: moved ? temperatureDeltaK : undefined,
    quantities: phaseAmountWithheld ? [] : quantities(event, typed, vessel),
    boundary: boundary(event),
    provenance: provenance(event),
    note: conceptNote(typed, event),
    safety: safetyNote(typed),
    ...(modelLimits.length > 0 ? { modelLimits } : {}),
    ...(phaseAmountWithheld ? { phaseAmountWithheld } : {}),
  };

  // A plain reading gets no card. The feed line IS the record of it, and a
  // summary that can only restate it is noise sitting on top of the log it
  // is summarizing. Everything else — anything the engine computed BESIDE
  // the number it read — still earns one.
  if (READING_ONLY_EVENTS.has(event.event) && !saysMoreThanTheReading(summary)) return null;

  return summary;
}

const EXTENSIVE = new Set(["mol", "g"]);

/**
 * What the card says after a second of the live clock (GUI-140).
 *
 * The clock runs on behind whatever the reader did last. A card per second
 * replaced the fizz they had just made by the last trickle of it, and put
 * back a card they had closed. So a tick never opens a card. It adds to the
 * open one what the same change went on to make, and takes its place only
 * for something that matters more.
 */
export function carryOn(shown: ResultSummary | null, tick: ResultSummary | null): ResultSummary | null {
  if (!shown || !tick) return shown;
  if (tick.event !== shown.event || tick.vessel !== shown.vessel || tick.subject !== shown.subject) {
    const outranks = PRIORITY.indexOf(tick.event) < PRIORITY.indexOf(shown.event);
    return outranks ? tick : shown;
  }
  return {
    ...shown,
    quantities: shown.quantities.map((quantity) => {
      const more = EXTENSIVE.has(quantity.unit)
        ? tick.quantities.find((other) => other.label === quantity.label && other.unit === quantity.unit)
        : undefined;
      return more ? { ...quantity, value: quantity.value + more.value } : quantity;
    }),
  };
}

/**
 * GUI-108 — whether the result card opens expanded, remembered per browser.
 *
 * Capping the card's height stops it from taking the journal pane, but a
 * reader who never wants the detail should be able to say so once. The
 * `<details>` is the control they already have; this is what makes the
 * answer stick.
 *
 * Expanded unless this browser says otherwise, and anything unreadable is
 * expanded — the card's whole purpose is the detail, so a private window
 * that throws on the property should show it, not hide it. The shape is
 * the one `equipmentCatalogue.ts` uses for the cupboard's sets chip.
 */
export const RESULT_CARD_OPEN_KEY = "kerotakis.result.expanded";

export function loadResultCardOpen(
  storage: { getItem(key: string): string | null } | null,
  key: string,
): boolean {
  if (!storage) return true;
  try {
    return storage.getItem(key) !== "off";
  } catch {
    // A private window throws on the property itself.
    return true;
  }
}

export function saveResultCardOpen(
  storage: { setItem(key: string, value: string): void } | null,
  key: string,
  open: boolean,
): void {
  if (!storage) return;
  try {
    storage.setItem(key, open ? "on" : "off");
  } catch {
    // The disclosure still works for this visit when persistence is not.
  }
}
