import { compareDecay } from "./foamForecast";

// EP 4 082 524 A1, p.18 [0149–0150]. One column per formulation in
// the source. These are foam thicknesses in mm after agitation.
export const source = "https://data.epo.org/publication-server/rest/v1.0/publication-dates/20221102/patents/EP4082524NWA1/document.pdf#page=18";
export const minutes = [0, 1, 3, 5, 10] as const;
export const series = [
  [32,34,34,33,33], [3,3,3,3,2.5], [2.5,2,1.5,1,.5], [2,2,1.5,1,.5],
  [3,2,2,1.5,1], [2,2,2,2,1], [4,1,1,1,0], [3,2,2,2,2],
  [15,1,0,0,0], [15,0,0,0,0], [20,17,15,5,1], [19,17,2,1,0],
  [20,9,3,2,0], [6,4,2,2,0],
].map(heights => ({ heights, ...compareDecay(minutes, heights, 3)! }));

// Every series has exactly two check points. Pool squared errors before
// taking the root, and let the reader check sensitivity to any one sample.
export function pooledError(key: keyof typeof series[number]["rmse"], omit?: number) {
  const included = series.filter((_, i) => i !== omit);
  return Math.sqrt(included.reduce((s, row) => s + row.rmse[key] ** 2, 0) / included.length);
}
