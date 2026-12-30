import { expect, it } from "vitest";
import expected from "../../../../tools/oracle/approved/geometry-kinetics.json";
import { replayFoam } from "./foamBalance";
import { KINDS } from "./glassware";
import { fitOxygen, oxygen, times, trainingCount } from "./oxygenCurve";

it("matches independent disk stacks in both directions and at the mouth", () => {
  expect(Object.keys(KINDS).sort()).toEqual(Object.keys(expected.glass).sort());
  for (const [kind, { area_cm2, fills }] of Object.entries(expected.glass)) {
    const glass = KINDS[kind]!;
    expect(Math.abs(glass.mouthAreaCm2 / area_cm2 - 1)).toBeLessThan(1e-6);
    fills.forEach((v, i) => {
      const h = (i + 1) / 20;
      expect(Math.abs(glass.heightToVolume(h) - v)).toBeLessThan(1e-6);
      expect(Math.abs(glass.volumeToHeight(v) - h)).toBeLessThan(1e-6);
    });
  }
});

it("recovers independent first-order rate estimates on the frozen training window", () => {
  expect(trainingCount).toBe(8);
  expect(oxygen.map(x => String(x.mg))).toEqual(Object.keys(expected.rates));
  for (const row of oxygen) {
    const rate = expected.rates[String(row.mg) as keyof typeof expected.rates];
    expect(fitOxygen(times, row.ml, trainingCount)!.k).toBeCloseTo(rate, 7);
  }
});

it("isolates film drainage from simultaneous gas loss in the replay", () => {
  for (const halfLife of [10, 180]) {
    const frames = replayFoam([1, 41], [5, 5], {
      glass: KINDS.beaker!, liquidMl: 20, capture: 1, halfLife,
      drainage: 10, kelvin: 298.15, gasFraction: 0.9,
    })!;
    const start = frames[1]!, end = frames[41]!;
    const ratio = (end.film / end.gas) / (start.film / start.gas);
    expect(ratio).toBeCloseTo(expected.liquid_ratio, 10);
  }
});
