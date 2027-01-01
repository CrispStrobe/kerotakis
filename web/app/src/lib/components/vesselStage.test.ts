import { describe, expect, it } from "vitest";
import { computeVesselHeadspace, vesselGrainColour } from "./vesselStage";

describe("computeVesselHeadspace", () => {
  it("prefers the scene's standing headspace volume over event reconstructions", () => {
    const res = computeVesselHeadspace(
      {
        pressure_pa: 150_000,
        headspace_volume_l: 0.18,
        headspace_moles: 0.011,
        temperature_k: 298.15,
        boundary: "sealed",
      },
      0.25,
      undefined,
      {
        kind: "seal",
        at: 1,
        magnitude: 0.5,
        headspace: { volumeL: 0.22, moles: 0.009, pressurePa: 120_000, source: "engine" },
      },
    );
    expect(res).toEqual({
      volumeL: 0.18,
      moles: 0.011,
      pressurePa: 150_000,
      source: "scene",
    });
  });

  it("falls back through ideal-gas, seal event, Boyle compression, and geometry", () => {
    const fromSeal = computeVesselHeadspace(
      {
        pressure_pa: 120_000,
        temperature_k: 298.15,
        boundary: "sealed",
      },
      0.25,
      undefined,
      {
        kind: "seal",
        at: 1,
        magnitude: 0.5,
        headspace: { volumeL: 0.21, moles: 0.008, pressurePa: 120_000, source: "engine" },
      },
    );
    expect(fromSeal.source).toBe("engine");
    expect(fromSeal.volumeL).toBe(0.21);

    const fromBoyle = computeVesselHeadspace(
      {
        pressure_pa: 202_650,
        temperature_k: 298.15,
        boundary: "sealed",
      },
      0.25,
      undefined,
      undefined,
    );
    expect(fromBoyle.source).toBe("boyle");
    expect(fromBoyle.volumeL).toBeGreaterThan(0);
    expect(fromBoyle.volumeL).toBeLessThan(0.25);

    const fromGeom = computeVesselHeadspace(
      {
        pressure_pa: 101_325,
        temperature_k: 298.15,
        boundary: "open",
      },
      0.25,
      undefined,
      undefined,
    );
    expect(fromGeom).toEqual({
      volumeL: 0.25,
      moles: 0,
      pressurePa: 101_325,
      source: "geometry",
    });
  });
});

describe("vesselGrainColour", () => {
  it("prefers explicit effect solid colour and falls back to matching scene solid sRGB", () => {
    const vessel = {
      solids: [{ species: "PbI2", srgb: [240, 200, 30] as [number, number, number] }],
    } as Parameters<typeof vesselGrainColour>[0];

    expect(
      vesselGrainColour(vessel, {
        kind: "precipitate",
        at: 1,
        magnitude: 0.5,
        species: "PbI2",
        solid: {
          species: "PbI2",
          name: "lead(II) iodide",
          moles: 0.01,
          molarVolumeLPerMol: 0.075,
          volumeL: 0.00075,
          colour: "#ffaa00",
        },
      }),
    ).toBe("#ffaa00");

    expect(
      vesselGrainColour(vessel, {
        kind: "precipitate",
        at: 1,
        magnitude: 0.5,
        species: "PbI2",
      }),
    ).toBe("rgb(240,200,30)");
  });
});
