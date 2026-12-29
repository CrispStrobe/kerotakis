import { expect, it } from "vitest";
import { decayEstimate } from "./foamDecay";
import { videoRecording } from "./foamVideo";
import { glassFor } from "./glassware";

const cylinder = "flask_p_pet_3_0x60_180x60";
const shoulder = "flask_p_glass_12_0x60_120x60_150x20_180x20";
function estimate(gaps: number[], vessel = cylinder, offsetS = 0, zoom = 1) {
  const scale = { height: 900 * zoom, width: 400 * zoom, rimY: 0, baseY: 900 * zoom, insideCm: 18, offsetS };
  const frames = gaps.map((gap, i) => ({
    videoSeconds: i, liquidY: 800 * zoom, foamY: (800 - gap) * zoom, overflow: false,
  }));
  return decayEstimate(videoRecording(vessel, "synthetic", "no gas production", scale, frames)!)!;
}

it("bounds the fit across a shoulder for every combination of one-pixel marker errors", () => {
  const gaps = [745, 640, 522, 350, 301, 240];
  const fit = estimate(gaps, shoulder);
  const g = glassFor(shoulder);
  // Four fit frames, two interfaces each. Refit all 256 corners directly.
  const lives = Array.from({ length: 256 }, (_, mask) => {
    const mark = (i: number) => mask & (1 << i) ? 1 : -1;
    const logV = gaps.slice(0, 4).map((gap, i) => Math.log(
      g.heightToVolume((100 + gap + mark(i * 2)) / 900) -
      g.heightToVolume((100 + mark(i * 2 + 1)) / 900)));
    const slope = logV.reduce((sum, v, t) => sum + (t - 1.5) * v, 0) / 5;
    return -Math.LN2 / slope;
  });
  expect(fit.markerRange.minSeconds).toBeCloseTo(Math.min(...lives), 9);
  expect(fit.markerRange.maxSeconds).toBeCloseTo(Math.max(...lives), 9);
  expect(fit.markerRange.minSeconds).toBeLessThan(fit.halfLifeSeconds);
  expect(fit.markerRange.maxSeconds).toBeGreaterThan(fit.halfLifeSeconds);
});

it("preserves unresolved upper limits, including in the exported JSON", () => {
  const fit = estimate([105, 101, 105, 100, 96, 93]);
  expect(fit.halfLifeSeconds).toBeGreaterThan(0);
  expect(fit.markerRange.minSeconds).toBeGreaterThan(0);
  expect(JSON.parse(JSON.stringify(fit)).markerRange.maxSeconds).toBeNull();
});

it("excludes held-out errors, is invariant to clock alignment and tightens with resolution", () => {
  const gaps = [400, 354, 302, 260, 231, 210];
  const fit = estimate(gaps);
  const changed = estimate([...gaps.slice(0, 4), 500, 300], cylinder, 1e8);
  expect(changed.markerRange).toEqual(fit.markerRange);
  expect(changed.halfLifeSeconds).toEqual(fit.halfLifeSeconds);
  expect(changed.rmseMl).toBeGreaterThan(fit.rmseMl);
  const sharper = estimate(gaps, cylinder, 0, 2);
  expect(sharper.markerRange.minSeconds).toBeGreaterThan(fit.markerRange.minSeconds);
  expect(sharper.markerRange.maxSeconds).toBeLessThan(fit.markerRange.maxSeconds!);
});

it("compares video forecasts in volume and keeps the original prediction fields", () => {
  const fit = estimate([400,350,300,250,200,150]);
  expect(fit.linearRmseMl).toBeCloseTo(0, 9);
  expect(fit.rmseMl).toBeGreaterThan(fit.linearRmseMl);
  expect(fit.persistenceRmseMl).toBeGreaterThan(fit.rmseMl);
  for (const r of fit.holdout) {
    expect(r.persistenceMl).toBe(fit.training.at(-1)!.ml);
    expect(r.predictedMl).toBeGreaterThan(r.linearMl);
  }
});
