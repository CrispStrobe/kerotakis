import { describe, expect, it } from "vitest";
import { atomModel } from "./atomModel";
import { ELEMENTS } from "./elements";

describe("neutral atom models", () => {
  it("accounts for every electron of all 118 elements", () => {
    for (const element of ELEMENTS) {
      const model = atomModel(element);
      expect(model.shells.reduce((sum, shell) => sum + shell.electrons, 0), element.symbol).toBe(element.z);
      for (const subshell of model.subshells) {
        expect(subshell.boxes.join("").length, `${element.symbol} ${subshell.name}`).toBe(subshell.electrons);
      }
    }
  });

  it("uses ground-state exceptions and labels theoretical configurations", () => {
    const occupancy = (z: number) => Object.fromEntries(
      atomModel(ELEMENTS[z - 1]!).subshells.map(({ name, electrons }) => [name, electrons]),
    );
    expect(occupancy(24)).toMatchObject({ "3d": 5, "4s": 1 });
    expect(occupancy(46)["5s"]).toBeUndefined();
    expect(occupancy(103)).toMatchObject({ "5f": 14, "7s": 2, "7p": 1 });
    expect(occupancy(110)).toMatchObject({ "6d": 9, "7s": 1 });
    expect(atomModel(ELEMENTS[108]!).predicted).toBe(true);
  });

  it("distinguishes main-group valence from nearby metal subshells", () => {
    expect(atomModel(ELEMENTS[16]!)).toMatchObject({ outer: 7, transition: false, inner: [] });
    expect(atomModel(ELEMENTS[45]!)).toMatchObject({
      outer: 0, transition: true, inner: [{ name: "4d", electrons: 10 }],
    });
  });
});
