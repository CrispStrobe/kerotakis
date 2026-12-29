import { survive } from "./foamBalance";
import { knownGlass } from "./glassware";

// Experiment 37.6, https://hwcchem.pages.dev/class/F570.pdf.
// Times in seconds, cumulative oxygen in cm³ (= mL). No inferred concentration.
export const times = [15,30,45,60,75,90,105,120,150,180,210,240];
export const oxygen = [
  { mg: 50, ml: [2,4,6,7,8,9,10,11,12,13,14,15] },
  { mg: 100, ml: [5,7,10,11,12,13,14,15,15,15,15,15] },
];
export const trainingCount = 8;

function valid(t: number[], v: number[]) {
  return t.length === v.length && t.every((s,i) =>
    Number.isFinite(s) && s > (t[i-1] ?? 0) &&
    Number.isFinite(v[i]) && v[i]! >= (v[i-1] ?? 0));
}

/** Profile least squares for V(t) = A(1-exp(-kt)). For fixed k the
 * amplitude has a closed form. Never use the final observed yield as A. */
export function fitOxygen(t: number[], v: number[], split: number) {
  if (!valid(t,v) || !Number.isInteger(split) || split < 3 || split >= t.length) return null;
  const train = t.slice(0,split), last = v[split-1]!;
  if (last <= v[0]!) return null;
  function profile(logK: number) {
    const k = Math.exp(logK);
    const basis = train.map(s => -Math.expm1(-k*s));
    const a = Math.max(last, basis.reduce((sum,b,i) => sum+b*v[i]!,0) /
      basis.reduce((sum,b) => sum+b*b,0));
    const error = basis.reduce((sum,b,i) => sum+(a*b-v[i]!)**2,0);
    return { k, a, error };
  }
  // Search on log time scales set only by training timestamps. An optimum
  // on a boundary means an unresolved linear ramp or instantaneous jump.
  const lo = Math.log(1e-6/train.at(-1)!), hi = Math.log(36/train[0]!);
  const step = (hi-lo)/128;
  let best = 0;
  let cost = Infinity;
  for (let i=0; i<=128; i++) {
    const { error } = profile(lo+i*step);
    if (error < cost) { best = i; cost = error; }
  }
  if (!best || best === 128) return null;
  let left = lo+(best-1)*step, right = lo+(best+1)*step;
  for (let i=0; i<64; i++) {
    const d = (right-left)/3;
    if (profile(left+d).error < profile(right-d).error) right -= d;
    else left += d;
  }
  const { k, a } = profile((left+right)/2);
  const predict = (s: number) => Number.isFinite(s) && s >= 0 && s <= t.at(-1)!
    ? -a*Math.expm1(-k*s) : null;
  const checks = t.slice(split);
  const rmse = (estimate: (s: number) => number) => Math.sqrt(
    checks.reduce((sum,s,i) => sum+(estimate(s)-v[split+i]!)**2,0)/checks.length);
  return { k, a, predict, rmse: rmse(s => predict(s)!), baseline: rmse(() => last) };
}

// Saturated household/dish-soap-surrogate in registry-source-v1.json.
// Scenario parameters only. The worksheet contains no foam observations.
export const soap = { capture: .85, gasFraction: .9, halfLife: 180 };

/** Integrate dB/dt = capture * dV/dt - lambda * B for uniform production
 * in each measured interval. B is gas in bubbles, not wet foam volume. */
export function retention(t: number[], v: number[], halfLife: number, capture: number) {
  if (!valid(t,v) || !Number.isFinite(halfLife) || halfLife <= 0 ||
      !Number.isFinite(capture) || capture < 0 || capture > 1) return null;
  let trapped = 0;
  return t.map((s,i) => {
    const x = Math.LN2 * (s-(t[i-1] ?? 0)) / halfLife;
    const made = v[i]!-(v[i-1] ?? 0);
    trapped = survive(trapped, made*capture, x);
    return { trapped, escaped: v[i]!-trapped, foam: trapped/soap.gasFraction };
  });
}

// Instantaneous projection above a fixed liquid surface. No inventory change.
export function projectHead(label: string, liquidMl: number, foamMl: number) {
  const g = knownGlass(label);
  if (!g || !Number.isFinite(liquidMl) || liquidMl <= 0 || liquidMl > g.capacity_ml ||
      !Number.isFinite(foamMl) || foamMl < 0) return null;
  const top = liquidMl+foamMl;
  const cm = (ml: number) => g.heightCm*g.volumeToHeight(Math.min(1,ml/g.capacity_ml));
  return { mm: 10*(cm(top)-cm(liquidMl)), excessMl: Math.max(0,top-g.capacity_ml) };
}

// Sensitivity of the fitted rate to omitting any one early observation.
// The interval is a deletion range, not a confidence interval.
export function oxygenChecks(index: number) {
  const target = oxygen[index]!, other = oxygen[1-index]!;
  const drop = (a: number[], j: number) => a.filter((_,i) => i !== j);
  const rates = times.slice(0,trainingCount).map((_,i) =>
    fitOxygen(drop(times,i),drop(target.ml,i),trainingCount-1)!.k);
  // Hold out the entire target dose. Test proportional catalyst activity
  // against unscaled transfer, without fitting any target values.
  const source = fitOxygen(times,other.ml,trainingCount)!;
  const score = (scale: number) => Math.sqrt(times.reduce((s,t,i) =>
    s+(-source.a*Math.expm1(-source.k*scale*t)-target.ml[i]!)**2,0)/times.length);
  return { low: Math.min(...rates), high: Math.max(...rates), sourceMg: other.mg,
    scaled: score(target.mg/other.mg), unchanged: score(1) };
}
