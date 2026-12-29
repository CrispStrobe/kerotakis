import { expect, it } from "vitest";
import { fitOxygen, oxygen, projectHead, retention, soap, times, trainingCount } from "./oxygenCurve";
import { glassFor } from "./glassware";

it("reserves four late readings per dose, including a perfect persistence control", () => {
  const [a,b] = oxygen.map(r => fitOxygen(times,r.ml,trainingCount)!);
  expect(a!.rmse).toBeCloseTo(.535879,5);
  expect(b!.rmse).toBeCloseTo(.459656,5);
  expect(a!.baseline).toBeCloseTo(Math.sqrt(7.5));
  expect(b!.baseline).toBe(0);
  expect(a!.predict(0)).toBe(0);
  for (const t of [-1,241,Infinity,NaN]) expect(a!.predict(t)).toBeNull();
  const changed = fitOxygen(times,[...oxygen[0]!.ml.slice(0,8),20,22,25,30],8)!;
  expect(changed.a).toBe(a!.a);
  expect(changed.k).toBe(a!.k);
  expect(changed.rmse).toBeGreaterThan(a!.rmse);
});

it("recovers a known exponential on irregular timestamps and rejects unresolved fits", () => {
  const t = [1,4,11,15,28,44];
  const fit = fitOxygen(t,t.map(s => 27*(1-Math.exp(-.05*s))),5)!;
  expect(fit.k).toBeCloseTo(.05,8);
  expect(fit.a).toBeCloseTo(27,7);
  for (const v of [[1,1,1,1],[0,2,1,3],[1,2,3,4],[1,2,NaN,4]]) {
    expect(fitOxygen([1,2,3,4],v,3)).toBeNull();
  }
});

it("conserves oxygen, loses half on a plateau and is independent of interval subdivision", () => {
  const trace = retention([20,30],[10,10],10,1)!;
  expect(trace[0]!.trapped).toBeCloseTo(10*.75/(2*Math.LN2),10);
  expect(trace[1]!.trapped).toBeCloseTo(trace[0]!.trapped/2,10);
  expect(retention([4,8,20],[2,4,10],10,1)![2]!.trapped).toBeCloseTo(trace[0]!.trapped,10);
  for (const {ml} of oxygen) for (const capture of [0,.85,1]) {
    retention(times,ml,soap.halfLife,capture)!.forEach(({trapped,escaped,foam},i) => {
      expect(trapped+escaped).toBeCloseTo(ml[i]!,12);
      expect(trapped).toBeLessThanOrEqual(ml[i]!*capture);
      expect(foam*soap.gasFraction).toBeCloseTo(trapped,12);
    });
  }
  expect(retention([1,2],[2,1],90,.4)).toBeNull();
  expect(retention([1],[2],0,.4)).toBeNull();
  expect(retention([1],[2],10,1.1)).toBeNull();
});

it("projects through the real shoulder and clips the head at the rim", () => {
  const label = "flask_p_glass_12_0x60_120x60_150x20_180x20";
  const cap = glassFor(label).capacity_ml;
  expect(projectHead(label,cap-1,4)!.excessMl).toBeCloseTo(3);
  expect(projectHead(label,cap-1,4)!.mm).toBeGreaterThan(projectHead(label,10,1)!.mm);
  expect(projectHead(label,cap,4)!.mm).toBe(0);
  expect(projectHead("unknown",1,2)).toBeNull();
  expect(projectHead(label,0,2)).toBeNull();
});
