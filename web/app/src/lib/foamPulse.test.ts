import { expect, it } from "vitest";
import { clearedFoam } from "./foamPulse";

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
