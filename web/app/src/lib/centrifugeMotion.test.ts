import { describe, expect, it } from "vitest";
import { centrifugeTracks, rotorPeriodSeconds, TUBE_INNER_X, TUBE_OUTER_X } from "./centrifugeMotion";
import type { CentrifugePopulation } from "./magnitudes";

const sample: CentrifugePopulation = {
  species: "CuO", particleDiameterUm: 40, particleSizeAssumed: false,
  particleDensityKgM3: 6300, terminalSpeedMS: .001,
  distanceM: .01, separatedFraction: .25, direction: "outward",
};

describe("centrifuge cutaway", () => {
  it("uses the modeled radial distance and stops at the appropriate end of the tube", () => {
    const outward = centrifugeTracks(sample, 5);
    const inward = centrifugeTracks({ ...sample, direction: "inward" }, 5);
    const first = outward[0]!;
    const last = inward.at(-1)!;
    expect(first.x + first.travel).toBeCloseTo(TUBE_OUTER_X);
    expect(last.x + last.travel).toBeCloseTo(TUBE_INNER_X);
    expect(outward[5]?.travel).toBeCloseTo(-(TUBE_INNER_X - TUBE_OUTER_X) * .25);
    expect(inward[5]?.travel).toBeCloseTo((TUBE_INNER_X - TUBE_OUTER_X) * .25);
    expect(first.duration).toBeLessThan(outward[5]!.duration);
  });

  it("leaves a neutral population still and an already settled sample out of the tracks", () => {
    expect(centrifugeTracks({ ...sample, direction: "neutral" }, 4).every((track) => track.travel === 0)).toBe(true);
    expect(centrifugeTracks({ ...sample, suspendedFraction: 0 }, 4)).toHaveLength(0);
    expect(centrifugeTracks({ ...sample, suspendedFraction: .5 }, 4)).toHaveLength(6);
  });

  it("shows a faster rotor at a higher RPM", () => {
    expect(rotorPeriodSeconds(1000)).toBeGreaterThan(rotorPeriodSeconds(3000));
    expect(rotorPeriodSeconds(3000)).toBeGreaterThan(0);
  });
});
