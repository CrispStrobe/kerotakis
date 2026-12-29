import type { Scene, ScriptResult } from "./host/EngineHost";

type Reading = { id: number; label: string; seconds: number; celsius: number; ph: number | null; liquidMl: number | null; surfaceLoss: { species: string; mol: number }[] };
type Extent = { reaction: string; equation: string; mol: number; molPerSecond: number };
type Dose = { heating: boolean; delivered: number; sensible: number; other: number; wall?: number; contents?: number };
export type Sample = Reading & { dose?: Dose; step: number; intervalSeconds: number | null; rates: Extent[]; excursionsC: number[] };
export type Frame = { step: number; readings: Sample[] };

function sceneReadings(scene?: Scene | null): Reading[] {
  return (scene?.vessels ?? []).flatMap(({ id, label, elapsed_s, temperature_k, badges, liquid }) => {
    if (!Number.isFinite(elapsed_s) || elapsed_s < 0 || !Number.isFinite(temperature_k) || temperature_k < 0) return [];
    const ph = badges?.find(b => b.key === "ph")?.value;
    const ml = (liquid?.volume_l ?? NaN) * 1000;
    return [{ id, label, seconds: elapsed_s, celsius: temperature_k - 273.15,
      ph: ph != null && Number.isFinite(ph) ? ph : null,
      liquidMl: Number.isFinite(ml) && ml > 0 ? ml : null, surfaceLoss: [] }];
  });
}

// Keep each evaporating species separate. Gas from reactions, boiling
// and transfer to a receiver have different ledgers.
function evaporation(events: unknown[], id: number) {
  const sums = new Map<string, number>();
  for (const event of events) {
    const e = event as Record<string, unknown> | null;
    if (e?.event !== "vapour_carried" || e.path !== "surface" || e.vessel !== id ||
        typeof e.species !== "string" || typeof e.moles !== "number" || !Number.isFinite(e.moles) || e.moles <= 0) continue;
    sums.set(e.species, (sums.get(e.species) ?? 0) + e.moles);
  }
  return Array.from(sums, ([species, mol]) => ({ species, mol })).filter(x => Number.isFinite(x.mol));
}

// A reacted event carries stoichiometric extent. Gas production can have
// a different coefficient and must never be added to that extent.
function intervalRates(events: unknown[], id: number, span: number): Extent[] {
  const sums = new Map<string, Extent>();
  for (const value of events) {
    if (!value || typeof value !== "object") continue;
    const e = value as Record<string, unknown>;
    if (e.event !== "reacted" || e.vessel !== id || typeof e.reaction !== "string" ||
        typeof e.equation !== "string" || typeof e.moles !== "number" || !Number.isFinite(e.moles) ||
        typeof e.seconds !== "number" || !Number.isFinite(e.seconds) || e.seconds <= 0) continue;
    const key = JSON.stringify([e.reaction, e.equation]);
    const mol = (sums.get(key)?.mol ?? 0) + e.moles;
    sums.set(key, { reaction: e.reaction, equation: e.equation, mol, molPerSecond: mol / span });
  }
  return [...sums.values()].filter(r => Number.isFinite(r.molPerSecond));
}

// Positive quantities follow the operator direction. The residual includes
// chemistry and escaping matter as well as latent heat.
function doseFor(events: unknown[], id: number, deltaC: number, legacyCapacity?: number): Dose | undefined {
  const transfers = events.filter((value): value is Record<string, unknown> => {
    const e = value as Record<string, unknown> | null;
    return e?.event === "energy_transferred" && e.vessel === id;
  });
  if (transfers.length !== 1) return;
  const { heating, delivered_j: delivered, sensible_j: sensible } = transfers[0]!;
  if (typeof heating !== "boolean" || typeof delivered !== "number" || typeof sensible !== "number" ||
      !Number.isFinite(delivered) || !Number.isFinite(sensible) || !Number.isFinite(delivered - sensible)) return;
  const capacity = "wall_capacity_j_per_k" in transfers[0]!
    ? transfers[0]!.wall_capacity_j_per_k : legacyCapacity;
  const wall = typeof capacity === "number" && capacity >= 0 ? capacity * deltaC * (heating ? 1 : -1) : undefined;
  const dose = { heating, delivered, sensible, other: delivered - sensible };
  if (wall === undefined || !Number.isFinite(sensible - wall)) return dose;
  return { ...dose, wall, contents: sensible - wall };
}

// Retain the last 500 accepted commands plus one baseline. Snapshots and
// script imports provide only their final scene, never intermediate samples.
export function recordThermal(history: Frame[], before: Scene | null, result: ScriptResult, step: number): Frame[] {
  if (!result.scene) return [];
  const previous = sceneReadings(before);
  const old = history.filter(f => f.step < step).slice(-500);
  if (old.at(-1)?.step !== step - 1 && previous.length) {
    old.push({ step: step - 1, readings: previous.map(r => ({
      ...r, step: step - 1, intervalSeconds: null, rates: [], excursionsC: [],
    })) });
  }
  const action = result.steps.length === 1 ? result.steps[0] : undefined;
  const wait = (action?.operator as { op?: string } | null)?.op === "wait";
  const readings = sceneReadings(result.scene).map(r => {
    const start = previous.find(v => v.id === r.id && v.label === r.label);
    const intervalSeconds = start && r.seconds > start.seconds ? r.seconds - start.seconds : null;
    const rates = wait && action && intervalSeconds ? intervalRates(action.events, r.id, intervalSeconds) : [];
    // A kinetic solve can warm and cool within one wait. The solver
    // reports those temperatures without timestamps. Do not plot them
    // as simultaneous with the final scene or fabricate a peak time.
    const excursionsC: number[] = [];
    if (start && action && r.seconds >= start.seconds) {
      for (const event of action.events) {
        const e = event as Record<string, unknown> | null;
        if (e?.event !== "temperature_changed" || e.vessel !== r.id) continue;
        for (const value of [e.from, e.to]) {
          if (typeof value !== "number" || !Number.isFinite(value) || value < 0) continue;
          const c = value - 273.15;
          if ((c > Math.max(r.celsius, start.celsius) + .005 || c < Math.min(r.celsius, start.celsius) - .005)
              && excursionsC.at(-1) !== c) excursionsC.push(c);
        }
      }
    }
    const surfaceLoss = wait && action && intervalSeconds ? evaporation(action.events, r.id) : [];
    const capacity = result.scene?.vessels.find(v => v.id === r.id)?.calibrated_wall_j_per_k;
    const dose = action && start ? doseFor(action.events, r.id, r.celsius - start.celsius, capacity) : undefined;
    return { ...r, step, intervalSeconds, rates, excursionsC, surfaceLoss, dose };
  });
  return [...old, { step, readings }];
}

export function thermalTrace(history: Frame[], id: number, position: number): Sample[] {
  const samples: Sample[] = [];
  let expected = position;
  for (let i = history.length - 1; i >= 0; i--) {
    const frame = history[i]!;
    if (frame.step > position) continue;
    if (frame.step !== expected--) break;
    const sample = frame.readings.find(r => r.id === id);
    const later = samples.at(-1);
    if (!sample || (later && (sample.label !== later.label || sample.seconds > later.seconds))) break;
    samples.push(sample);
  }
  return samples.reverse();
}

export function thermalSummary(samples: Sample[]) {
  if (!samples.length) return null;
  let low = samples[0]!, high = low;
  for (const sample of samples) {
    if (sample.celsius > high.celsius) high = sample;
    if (sample.celsius < low.celsius) low = sample;
  }
  return { low, high, last: samples.at(-1)! };
}

export type SamplingRun = (seconds: number, count: number, signal: AbortSignal, progress: (done: number) => void) => Promise<void>;

export function validSampling(seconds: number, count: number) {
  return Number.isInteger(seconds) && seconds >= 1 && seconds <= 3600 &&
    Number.isInteger(count) && count >= 2 && count <= 60;
}

export function plotOptions(samples: Sample[], evaporationLabel: string) {
  const fields = new Map<string, { name: string; unit?: string; points: [number, number][] }>();
  for (const sample of samples) {
    for (const rate of sample.rates) {
      const key = JSON.stringify([rate.reaction, rate.equation]);
      if (!fields.has(key)) fields.set(key, { name: rate.equation, unit: "µmol/s", points: [] });
      fields.get(key)!.points.push([sample.step, rate.molPerSecond * 1e6]);
    }
    if (!sample.intervalSeconds) continue;
    for (const loss of sample.surfaceLoss) {
      const key = "surface:" + loss.species;
      if (!fields.has(key)) fields.set(key, { name: evaporationLabel + " · " + loss.species, unit: "µmol/s", points: [] });
      fields.get(key)!.points.push([sample.step, loss.mol * 1e6 / sample.intervalSeconds]);
    }
  }
  return fields;
}
