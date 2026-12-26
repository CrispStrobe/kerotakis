import { expect, it } from "vitest";
import { clearedFoam, foamHistory } from "./foamPulse";

it("forgets a previous foam head only on complete removal from its own vessel", () => {
  for (const event of ["foam_removed", "discarded", "vessel_removed"]) {
    expect(clearedFoam({ event, vessel: 2 })).toEqual([2]);
  }
  expect(clearedFoam({ event: "filtered", from: 3, to: 5 })).toEqual([3]);
  expect(clearedFoam({ event: "safety_veto", vessel: 3 })).toEqual([]);
  expect(clearedFoam({ event: "mixed", a: 2, b: 4, fraction_a: .3, fraction_b: 1 })).toEqual([4]);
  for (const event of [{ event: "spill_created", source: 3 }, { event: "transferred", from: 3, to: 4 }]) {
    expect(clearedFoam({ ...event, fraction: .4 })).toEqual([]);
    expect(clearedFoam({ ...event, fraction: 1 })).toEqual([3]);
  }
});

it("ages one standing head through replay but restarts after skimming in a script", () => {
  const pulse = { kind: "foam", at: 1, magnitude: 1, foam: { halfLifeSeconds: 30 } } as const;
  const first = foamHistory(null, 3, pulse);
  expect(foamHistory(first, 20)).toBe(first);
  const next = foamHistory(first, 22, { ...pulse, foam: { halfLifeSeconds: 10 } });
  expect(next).toMatchObject({ bornS: 3, halfLifeS: 10 });
  const reset = { ...pulse, foamPulse: { addedLiters: .2, restart: 20 } };
  const clean = foamHistory(next, 24, reset);
  expect(clean).toMatchObject({ bornS: 24, halfLifeS: 30 });
  expect(foamHistory(clean, 29, reset)).toBe(clean);
  expect(foamHistory(clean, 31, { ...reset, foamReplay: 21 })).toBe(clean);
  expect(foamHistory(clean, 2)).toEqual({ bornS: 2 });
});
