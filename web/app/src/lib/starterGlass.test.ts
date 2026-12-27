import { describe, expect, it } from "vitest";
import { glassFor } from "./glassware";
import { STARTER_GLASSES, STARTERS, starterDoses, starterGlass, starterKinds } from "./starters";

describe("starter glassware", () => {
  const a = { mouth: 18, neck: 30, shoulder: 45 };
  const b = { mouth: 36, neck: 30, shoulder: 45 };

  it("keeps all presets, including the original comparison, as the same commands", () => {
    for (const kind of STARTER_GLASSES) {
      expect(starterGlass(kind, a, b)).toBe(kind);
      expect(starterKinds(kind)).toEqual([kind]);
    }
    expect(starterKinds(starterGlass("pair", a, b))).toEqual(["flask", "wide_flask"]);
  });

  it("uses only the first design in a single-flask experiment", () => {
    expect(starterKinds(starterGlass("custom", a, b))).toEqual(["flask_18_30_45"]);
  });

  it("freezes both designs at launch and keeps their dose and capacity equal", () => {
    const first = { ...a }, second = { ...b };
    const selection = starterGlass("custom_pair", first, second);
    first.mouth = 24;
    second.shoulder = 30;
    const kinds = starterKinds(selection);
    expect(kinds).toEqual(["flask_18_30_45", "flask_36_30_45"]);
    expect(starterKinds(starterGlass("custom_pair", first, second)))
      .toEqual(["flask_24_30_45", "flask_36_30_30"]);
    const shapes = kinds.map(kind => glassFor(kind));
    expect(shapes.map(g => g.capacity_ml)).toEqual([250, 250]);
    expect(shapes.map(g => Math.round(g.mouthMm))).toEqual([18, 36]);
    const starter = STARTERS.find(s => s.id === "toothpaste")!;
    const doses = starterDoses(starter, kinds.map((_, i) => i + 1));
    expect(doses.length).toBeGreaterThan(1);
    for (const [left, right] of doses) {
      expect(left).toMatch(/^add v2 /);
      expect(right).toBe(left!.replace("v2 ", "v3 "));
    }
  });
});
