import { describe, expect, it } from "vitest";
import { ORBITALS, orbitalMesh, rotateOrbitalPoint } from "./orbitalShapes";

describe("orbital angular shapes", () => {
  it("places p and d lobes on their named axes and planes", () => {
    expect(ORBITALS["p𝓏"](1, 0, 0)).toBe(0);
    expect(ORBITALS["p𝓏"](0, 0, 1)).toBe(1);
    expect(ORBITALS["p𝓏"](0, 0, -1)).toBe(-1);
    expect(ORBITALS["dₓᵧ"](1, 0)).toBe(0);
    expect(ORBITALS["dₓᵧ"](Math.SQRT1_2, -Math.SQRT1_2)).toBeCloseTo(-1);
    expect(ORBITALS["d(z²)"](0, 0, 1)).toBe(1);
    expect(ORBITALS["d(z²)"](1, 0, 0)).toBe(-0.5);
  });

  it("meshes both phases of a p orbital and preserves distances under rotation", () => {
    const mesh = orbitalMesh("pₓ");
    expect(mesh.some((face) => face.positive)).toBe(true);
    expect(mesh.some((face) => !face.positive)).toBe(true);
    expect(orbitalMesh("s").every((face) => face.positive)).toBe(true);
    const rotated = rotateOrbitalPoint([1, 0, 0], Math.PI / 2, 0);
    expect(rotated[2]).toBeCloseTo(-1);
    expect(Math.hypot(...rotated)).toBeCloseTo(1);
  });
});
