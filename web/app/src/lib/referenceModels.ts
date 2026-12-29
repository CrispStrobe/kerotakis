/** Empirical reference fits. Never write these rates back into the bench:
 * the source observables, exposure areas and materials are study-specific. */
export type Point = readonly [number, number];
type Law = "arrhenius" | "power";
export type RateStudy = {
  law: Law; points: readonly Point[]; fixed: string; unit: string; source: string; doi: string;
};

// SI molar gas constant, J/(mol K). Temperature axes in kelvin.
const R = 8.31446261815324;
const aluminium = {
  unit: "mL H₂/(cm²·min)", doi: "10.3390/ma6062436",
};
export const studies: Record<"zinc" | "aluminium" | "acid", RateStudy> = {
  zinc: {
    law: "arrhenius", points: [[318, 15.56], [328, 19.44], [338, 31.11]],
    fixed: "Zn · 1 M HCl · 3 h", unit: "mg/(cm²·h)",
    source: "Pesha et al. (2023) · 1", doi: "10.15406/japlr.2023.12.00424",
  },
  // Hassan & Zaafarany (CC BY 3.0). Use gas readings, not the parenthesised
  // gravimetric value. Area units follow the definition of S in the methods.
  aluminium: {
    ...aluminium, law: "arrhenius", points: [[303.15, .95], [308.15, 1.22], [313.15, 1.46]],
    fixed: "Al · 4 M HCl", source: "Hassan & Zaafarany (2013) · 1",
  },
  acid: {
    ...aluminium, law: "power", points: [[2, .39], [3, .77], [4, 1.46], [5, 1.98]],
    fixed: "Al · 40 °C", source: "Hassan & Zaafarany (2013) · 2",
  },
};

export function fitRate(law: Law, points: readonly Point[]) {
  if (points.length < 2 || points.some(([x, y], i) =>
    !Number.isFinite(x) || !Number.isFinite(y) || x <= 0 || y <= 0 ||
    (i > 0 && x <= points[i - 1]![0]))) throw new Error("Invalid rate measurements");
  const transform = (x: number) => law === "arrhenius" ? -1 / (R * x) : Math.log(x);
  const mean = (f: (x: number, y: number) => number) =>
    points.reduce((sum, [x, y]) => sum + f(x, y), 0) / points.length;
  const x0 = mean(transform), y0 = mean((_, y) => Math.log(y));
  const slope = mean((x, y) => (transform(x) - x0) * (Math.log(y) - y0)) /
    mean(x => (transform(x) - x0) ** 2);
  if (!Number.isFinite(slope)) throw new Error("Unresolved rate slope");
  const min = points[0]![0], max = points.at(-1)![0];
  function predict(x: number) {
    if (!Number.isFinite(x) || x < min || x > max) return null;
    return Math.exp(y0 + slope * (transform(x) - x0));
  }
  return { min, max, slope, predict };
}

export function calibrate(study: RateStudy) {
  const { law, points } = study;
  const fit = fitRate(law, points);
  // Exclude each interior reading in turn. Removing either endpoint would
  // require extrapolation, so neither endpoint earns a validation score.
  const checks = points.slice(1, -1).map(([x, observed], i) => {
    const training = points.filter((_, j) => j !== i + 1);
    const predicted = fitRate(law, training).predict(x)!;
    return { x, observed, predicted, errorPct: 100 * (predicted / observed - 1) };
  });
  return { ...fit, checks };
}

// Emami et al. (2022), Table 5, 25 °C. Foam height in the column, not
// volume in a tapered vessel. Concentrations are multiples of the CMC.
export const foamDoi = "10.1021/acsomega.2c00314";
export const foams = [
  ["SDS", 1, "0.5 M NaCl", 6, 2.8, 375],
  ["SDS", 1, "0.01 M CaCl₂", 6, 2.25, 310],
  ["LA-7", .1, "—", 6, 1.5, 170],
  ["SDS", 5, "0.001 M CaCl₂", 8.5, 4.5, 150],
  ["LA-7", 5, "0.001 M NaCl", 7.5, 4, 125],
  ["SDS", 5, "0.001 M NaCl", 6, 3.5, 100],
  ["LA-7", .01, "1 M CaCl₂", 4, .5, 25],
  ["SDS", .01, "0.001 M CaCl₂", 2, .4, 25],
  ["SDS", .01, "0.001 M CaCl₂", 2, .4, 20],
] as const;

export function foamModel(index: number) {
  const row = foams[index];
  if (!Number.isInteger(index) || !row) throw new Error("Unknown foam");
  const [agent, cmc, salt, ph, height, half] = row;
  const matches = foams.filter(([a, c, s, p, h]) =>
    a === agent && c === cmc && s === salt && p === ph && h === height);
  const halfTimes = [...new Set(matches.map(f => f[5]))].sort((a, b) => a - b);
  const decayPerMinute = Math.LN2 / half;
  function predict(minutes: number) {
    if (!Number.isFinite(minutes) || minutes < 0 || minutes > half) return null;
    return height * Math.exp(-decayPerMinute * minutes);
  }
  return { agent, cmc, salt, ph, height, half, halfTimes, decayPerMinute, predict };
}
