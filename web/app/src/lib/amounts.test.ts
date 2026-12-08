import { describe, expect, it } from "vitest";
import { amountUnits, quickAmounts, reagentDoseCommand, suggestedReagentDose } from "./amounts";
import { SOLUTION_UNITS } from "./solutions";

const water = { key: "water", phase: "liquid" };
const acid = { key: "HCl", phase: "liquid", hazards: ["corrosive"] };
const acidBottle = {
  key: "hydrochloric_acid_37_percent",
  phase: "liquid",
  stock: { species: "HCl", label: "37% w/w" },
};
const alkali = { key: "KOH", phase: "solid", hazards: ["corrosive"] };
const salt = { key: "NaCl", phase: "solid" };
const oxygen = { key: "O2", phase: "gas" };
const indicator = { key: "phenolphthalein", phase: "solid", indicator: true };

describe("suggested cabinet doses", () => {
  it("scales water doses to the target vessel across the display levels", () => {
    for (const register of ["lv1", "lv2", "lv3"]) {
      expect(suggestedReagentDose(water, 400, register)).toEqual({ value: 100, unit: "mL", concentration: "" });
      expect(suggestedReagentDose(water, 50, register)).toEqual({ value: 10, unit: "mL", concentration: "" });
      expect(suggestedReagentDose(water, 2000, register)).toEqual({ value: 0.5, unit: "L", concentration: "" });
    }
  });

  it("starts HCl dilute and uses a smaller dose for explicitly chosen concentrated stock", () => {
    expect(suggestedReagentDose(acid, 400, "lv1")).toEqual({ value: 10, unit: "mL", concentration: "0.1M" });
    expect(suggestedReagentDose(acid, 50, "lv1")).toEqual({ value: 2.5, unit: "mL", concentration: "0.1M" });
    expect(suggestedReagentDose(acid, 400, "lv1", "37%")).toEqual({ value: 1, unit: "mL", concentration: "37%" });
    expect(suggestedReagentDose(acidBottle, 400, "lv1")).toEqual({ value: 1, unit: "mL", concentration: "" });
  });

  it("suggests smaller doses for hazardous solids, gases and indicators", () => {
    expect(suggestedReagentDose(alkali, 400, "lv1")).toEqual({ value: 0.1, unit: "g", concentration: "" });
    expect(suggestedReagentDose(alkali, 400, "lv3")).toEqual({ value: 0.001, unit: "mol", concentration: "" });
    expect(suggestedReagentDose(salt, 400, "lv3")).toEqual({ value: 0.01, unit: "mol", concentration: "" });
    expect(suggestedReagentDose(oxygen, 400, "lv1")).toEqual({ value: 0.001, unit: "mol", concentration: "" });
    expect(suggestedReagentDose(indicator, 400, "lv3")).toEqual({ value: 0.001, unit: "g", concentration: "" });
  });

  it("makes a drop use the concentration and vessel size of the initial form", () => {
    expect(reagentDoseCommand(1, acid, 50, "lv2")).toBe("add v2 HCl 2.5mL 0.1M");
    expect(reagentDoseCommand(0, acidBottle, 400, "lv1")).toBe("add v1 hydrochloric_acid_37_percent 1mL");
    expect(reagentDoseCommand(1, water, 50, "lv2")).toBe("add v2 water 10mL");
  });

  it("offers every suggestion's unit in the corresponding form", () => {
    for (const register of ["lv1", "lv2", "lv3"]) {
      for (const item of [water, acid, acidBottle, alkali, salt, oxygen, indicator]) {
        const { unit, concentration } = suggestedReagentDose(item, 400, register);
        const units = concentration || "stock" in item ? SOLUTION_UNITS : amountUnits(register, item.phase);
        expect(units).toContain(unit);
      }
    }
  });

  it("keeps the existing shortcut amounts for authored lesson kits", () => {
    expect(quickAmounts("lv1", "solid")).toEqual(["1pinch", "1g"]);
    expect(quickAmounts("lv1", "liquid")).toEqual(["1cup", "100mL"]);
    expect(quickAmounts("lv2", "solid")).toEqual(["0.1mol", "0.01mol", "1g"]);
    expect(quickAmounts("lv3", "liquid")).toEqual(["0.1mol", "10mL", "100mL"]);
  });
});
