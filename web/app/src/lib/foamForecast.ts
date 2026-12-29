/** Times and quantities use the caller's units. No pooling of heights with
 * volumes, or of formulations. Only the prefix can affect coefficients. */
export function compareDecay(times: readonly number[], amounts: readonly number[], split: number) {
  if (times.length !== amounts.length || !Number.isInteger(split) || split < 2 ||
      split >= times.length || times.some((t, i) => !Number.isFinite(t) || (i && t <= times[i - 1]!)) ||
      amounts.some(y => !Number.isFinite(y) || y < 0)) return null;
  const train = amounts.slice(0, split);
  const mean = (a: number[]) => a.reduce((s, v) => s + v, 0) / split;
  const elapsed = times.map(t => t - times[0]!);
  const center = mean(elapsed.slice(0, split));
  const dx = elapsed.map(t => t - center);
  const ss = dx.slice(0, split).reduce((s, x) => s + x * x, 0);
  if (!(ss > 0 && Number.isFinite(ss))) return null;
  const weights = dx.slice(0, split).map(x => x / ss);
  const slope = (values: number[], origin: number) =>
    values.reduce((s, v, i) => s + weights[i]! * (v - origin), 0);
  const last = train.at(-1)!;
  // A rising, flat or already collapsed training series cannot identify
  // a positive decay constant. Keep the last reading as an explicit fallback.
  const declining = last < train[0]!;
  const logs = train.every(v => v > 0) ? train.map(Math.log) : null;
  const intercept = logs ? mean(logs) : 0;
  const rate = logs && declining ? slope(logs, intercept) : 0;
  const origin = mean(train);
  const gradient = declining ? slope(train, origin) : 0;
  const forecasts = dx.slice(split).map((x, i) => ({
    time: times[i + split]!, measured: amounts[i + split]!,
    exponential: rate < 0 ? Math.exp(intercept + rate * x) : last,
    linear: gradient < 0 ? Math.max(0, origin + gradient * x) : last,
    persistence: last,
  }));
  const error = (key: "exponential" | "linear" | "persistence") =>
    Math.sqrt(forecasts.reduce((s, f) => s + (f[key] - f.measured) ** 2, 0) / forecasts.length);
  const rmse = { exponential: error("exponential"), linear: error("linear"), persistence: error("persistence") };
  if (!Object.values(rmse).every(Number.isFinite) || !Number.isFinite(rate + gradient)) return null;
  return { forecasts, rmse, weights, intercept, rate, gradient };
}
