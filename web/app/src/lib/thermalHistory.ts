import type { Scene, ScriptResult } from "./host/EngineHost";

type Reading = { id: number; label: string; seconds: number; celsius: number };
type Extent = { reaction: string; equation: string; mol: number; molPerSecond: number };
export type Sample = Reading & { step: number; intervalSeconds: number | null; rates: Extent[]; excursionsC: number[] };
export type Frame = { step: number; readings: Sample[] };

function sceneReadings(scene?: Scene | null): Reading[] {
  return (scene?.vessels ?? []).flatMap(({ id, label, elapsed_s, temperature_k }) =>
    Number.isFinite(elapsed_s) && elapsed_s >= 0 && Number.isFinite(temperature_k) && temperature_k >= 0
      ? [{ id, label, seconds: elapsed_s, celsius: temperature_k - 273.15 }] : []);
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
    return { ...r, step, intervalSeconds, rates, excursionsC };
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
