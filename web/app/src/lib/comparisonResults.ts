import type { CodexAssertion, CodexAssertionSample } from "./codex";
import type { Scene } from "./host/EngineHost";

export interface ComparisonSnapshot {
  step: "initial" | "final" | `after:${number}`;
  scene: Scene | null;
  inventory?: ReadonlyMap<number, ReadonlyMap<string, number>>;
  events?: readonly unknown[];
}
export interface ComparisonCell { sample: CodexAssertionSample; vessel: string | null; value: number | null; unit: string }
export interface ComparisonRow { kind: CodexAssertion["kind"]; cells: ComparisonCell[]; holds: boolean | null }

const vesselNumber = (vessel?: string) => vessel?.match(/^v(\d+)$/)?.[1];
/** Sum the engine's stored portions, as the native Codex checker does. */
export function comparisonInventory(snapshot: string | null): ComparisonSnapshot["inventory"] {
  if (!snapshot) return undefined;
  try {
    const data = JSON.parse(snapshot) as {
      vessels?: { id: number; contents?: { species: string; moles: number }[] }[];
    } | null;
    if (!Array.isArray(data?.vessels)) return undefined;
    const vessels = new Map<number, Map<string, number>>();
    for (const vessel of data.vessels) {
      if (!Number.isInteger(vessel?.id) || !Array.isArray(vessel.contents)) continue;
      const amounts = new Map<string, number>();
      for (const portion of vessel.contents) {
        if (typeof portion?.species !== "string" || !Number.isFinite(portion.moles)) continue;
        amounts.set(portion.species, (amounts.get(portion.species) ?? 0) + portion.moles);
      }
      vessels.set(vessel.id, amounts);
    }
    return vessels;
  } catch {
    return undefined;
  }
}

// Match the numeric fields admitted by the native Codex checker.
const EVENT_FIELDS: Record<string, ReadonlySet<string>> = {
  cell_voltage: new Set(["volts", "standard_volts"]),
  acid_metal_cell_voltage: new Set(["volts", "ph"]),
  measured: new Set(["value"]),
};

function eventValue(sample: CodexAssertionSample, events: readonly unknown[]): { value: number | null; unit: string } {
  const missing = { value: null, unit: "" };
  if (sample.vessel || !sample.step.startsWith("after:")) return missing;
  const [kind, field, extra] = sample.metric.slice(6).split(".");
  if (!kind || !field || extra !== undefined || !EVENT_FIELDS[kind]?.has(field)) return missing;
  const matches = events.filter((event): event is Record<string, unknown> =>
    event !== null && typeof event === "object" && (event as Record<string, unknown>).event === kind);
  if (matches.length !== 1) return missing;
  const value = matches[0]?.[field];
  if (typeof value !== "number" || !Number.isFinite(value)) return missing;
  const measuredUnit = matches[0]?.unit;
  const unit = kind === "measured" ? (typeof measuredUnit === "string" ? measuredUnit : "") : field === "ph" ? "pH" : "V";
  return { value, unit };
}

export function metricValue(scene: Scene | null, sample: CodexAssertionSample, vesselNumbers: readonly number[] = [], vesselOffset = 0,
  inventory?: ComparisonSnapshot["inventory"], events: readonly unknown[] = []): { value: number | null; unit: string } {
  if (sample.metric.startsWith("event:")) return eventValue(sample, events);
  const all = scene?.vessels ?? [];
  const number = vesselNumber(sample.vessel);
  const vessels = number === undefined
    ? all.filter((v) => vesselNumbers.length === 0 || vesselNumbers.includes(v.id + 1))
    : all.filter((v) => v.id === Number(number) - 1 + vesselOffset);
  const first = vessels[0];
  if (number !== undefined && first === undefined) return { value: null, unit: "" };
  if (sample.metric === "mass_g") return { value: vessels.reduce((n, v) => n + v.mass_g, 0), unit: "g" };
  if (sample.metric === "elapsed_s") return { value: vessels.reduce((n, v) => n + v.elapsed_s, 0), unit: "s" };
  if (sample.metric === "temperature_c") return { value: first ? first.temperature_k - 273.15 : null, unit: "°C" };
  if (sample.metric === "pressure_kpa") return { value: first ? first.pressure_pa / 1_000 : null, unit: "kPa" };
  if (sample.metric === "ph") return { value: first?.badges.find((b) => b.key === "ph")?.value ?? null, unit: "pH" };
  if (sample.metric.startsWith("moles:")) {
    const species = sample.metric.slice(6);
    const amounts = vessels.map((vessel) => {
      const contents = inventory?.get(vessel.id);
      return contents ? contents.get(species) ?? 0 : undefined;
    });
    const value = amounts.length && amounts.every((amount) => amount !== undefined)
      ? amounts.reduce<number>((sum, amount) => sum + (amount ?? 0), 0) : null;
    return { value, unit: "mol" };
  }
  return { value: null, unit: "" };
}
function relationHolds(assertion: CodexAssertion, values: number[]): boolean | null {
  if (values.length < 2) return null;
  const tolerance = assertion.tolerance ?? 1e-9;
  const kind = assertion.kind;
  if (kind === "increasing") return values.slice(1).every((value, i) => value > values[i]! + tolerance);
  if (kind === "decreasing") return values.slice(1).every((value, i) => value < values[i]! - tolerance);
  if (kind === "ratio") {
    if (values.length !== 2 || assertion.ratio === undefined) return null;
    const expected = assertion.ratio * values[0]!;
    const allowed = tolerance + (assertion.relative_tolerance ?? 0) * Math.max(Math.abs(expected), Math.abs(values[1]!));
    return Math.abs(values[1]! - expected) <= allowed;
  }
  return values.slice(1).every((value) => {
    const first = values[0]!;
    const allowed = tolerance + (assertion.relative_tolerance ?? 0) * Math.max(Math.abs(first), Math.abs(value));
    return Math.abs(value - first) <= allowed;
  });
}
export function comparisonRows(assertions: readonly CodexAssertion[], snapshots: readonly ComparisonSnapshot[], vesselNumbers: readonly number[] = [], vesselOffset = 0): ComparisonRow[] {
  return assertions.map((assertion) => {
    const cells = assertion.samples.map((sample) => {
      const snapshot = snapshots.find((item) => item.step === sample.step);
      return {
        sample,
        vessel: sample.vessel ? `v${Number(vesselNumber(sample.vessel)) + vesselOffset}` : null,
        ...metricValue(snapshot?.scene ?? null, sample, vesselNumbers, vesselOffset, snapshot?.inventory, snapshot?.events),
      };
    });
    const values = cells.map((cell) => cell.value);
    return { kind: assertion.kind, cells, holds: values.some((v) => v === null) ? null : relationHolds(assertion, values as number[]) };
  });
}
