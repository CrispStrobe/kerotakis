import { expect, it } from "vitest";
import { compareDecay } from "./foamForecast";
import { minutes, pooledError, series } from "./foamSeries";

it("keeps all 70 measurements, including eleven zero heights", () => {
  expect(series).toHaveLength(14);
  expect(series.flatMap(r => r.heights)).toHaveLength(70);
  expect(series.flatMap(r => r.heights).filter(v => !v)).toHaveLength(11);
  expect(series.filter(r => r.rate === 0)).toHaveLength(5);
  expect(series[8]!.forecasts[0]!.exponential).toBe(0);
  expect(series[0]!.forecasts[1]!.linear).toBe(34);
  expect(series[11]!.forecasts[1]!.linear).toBe(0);
});

it("scores both later times in mm and exposes sensitivity to formulation 11", () => {
  expect(pooledError("linear")).toBeCloseTo(1.577937586, 8);
  expect(pooledError("exponential")).toBeCloseTo(1.965799780, 8);
  expect(pooledError("persistence")).toBeCloseTo(3.396426694, 8);
  expect(pooledError("exponential",10)).toBeCloseTo(.559822978, 8);
  expect(pooledError("linear",10)).toBeCloseTo(.858572526, 8);
});

it("predicts from the prefix only and uses actual elapsed times", () => {
  const first = compareDecay(minutes, [8,4,1,0,0], 3)!;
  const changed = compareDecay(minutes.map(t => 1e8 + 60*t), [8,4,1,200,5], 3)!;
  for (const [i,f] of first.forecasts.entries()) {
    expect(f.exponential).toBeCloseTo(8 * 2 ** -f.time, 12);
    expect(f.exponential).toBeCloseTo(changed.forecasts[i]!.exponential, 12);
    expect(f.linear).toBe(changed.forecasts[i]!.linear);
    expect(f.persistence).toBe(1);
  }
  expect(changed.rmse.linear).toBeGreaterThan(first.rmse.linear);
});

it("refuses nonphysical measurements and incomplete splits", () => {
  for (const split of [1,2.1,3]) expect(compareDecay([0,1,2],[3,2,1],split)).toBeNull();
  for (const y of [-1,NaN,Infinity]) expect(compareDecay([0,1,2],[3,2,y],2)).toBeNull();
  expect(compareDecay([0,1,1],[3,2,1],2)).toBeNull();
  expect(compareDecay([0,1,2],[3,2],2)).toBeNull();
});
