import type { ShelfItem } from "./session.svelte";
import { defaultConcentration, solutionCommand } from "./solutions";

/** Quick buttons for authored lesson kits. */
export function quickAmounts(register: string, phase: string): string[] {
  if (register === "lv1") {
    return phase === "liquid" ? ["1cup", "100mL"] : ["1pinch", "1g"];
  }
  // A lab register counts in moles first: 0.1 mol is a sensible bench
  // quantity for a solid or a liquid alike, and it is the unit every
  // equation and readout on these registers speaks.
  return phase === "liquid" ? ["0.1mol", "10mL", "100mL"] : ["0.1mol", "0.01mol", "1g"];
}

export type AmountUnit = "mL" | "L" | "g" | "mol" | "drop" | "pinch";

export function amountUnits(register: string, phase: string): AmountUnit[] {
  if (phase === "liquid") {
    return register === "lv1" ? ["mL", "L", "drop", "g", "mol"] : ["mol", "mL", "L", "g"];
  }
  if (phase === "gas" || phase === "aqueous") return ["mol", "g"];
  return register === "lv1" ? ["g", "pinch", "mol"] : ["mol", "g"];
}

type DoseItem = Pick<ShelfItem, "key" | "phase" | "stock" | "solvent" | "indicator" | "hazards">;
type DoseAmount = { value: number; unit: AmountUnit };

function solventAmount(capacityMl: number): DoseAmount {
  const fraction = capacityMl >= 100 ? capacityMl / 4 : capacityMl / 5;
  if (capacityMl >= 1000) {
    return { value: Math.round(fraction / 50) / 20, unit: "L" };
  }
  return { value: Math.max(1, Math.round(fraction / 5) * 5), unit: "mL" };
}

function reagentVolume(capacityMl: number, preferredMl: number): DoseAmount {
  const vesselAllowance = Math.max(0.1, Math.round(capacityMl / 2) / 10);
  return { value: Math.min(preferredMl, vesselAllowance), unit: "mL" };
}

/** Suggested doses are editable inputs for the simulator. */
export function suggestedReagentDose(
  item: DoseItem,
  capacityMl: number,
  register: string,
  concentration = defaultConcentration(register, item.key),
): DoseAmount & { concentration: string } {
  const smallDose = Boolean(item.hazards?.length);
  let amount: DoseAmount;
  if (item.stock) {
    amount = reagentVolume(capacityMl, 1);
  } else if (concentration) {
    const usual = defaultConcentration(register, item.key);
    const preferredMl = concentration === usual ? (usual === "0.1M" ? 10 : 5) : 1;
    amount = reagentVolume(capacityMl, preferredMl);
  } else if (item.phase === "liquid") {
    amount = item.key === "water" || item.solvent
      ? solventAmount(capacityMl)
      : reagentVolume(capacityMl, item.indicator ? 1 : smallDose ? 2 : 10);
  } else if (item.phase === "gas" || item.phase === "aqueous") {
    amount = { value: 0.001, unit: "mol" };
  } else if (item.indicator) {
    amount = { value: 0.001, unit: "g" };
  } else if (register === "lv1") {
    amount = { value: smallDose ? 0.1 : 1, unit: "g" };
  } else {
    amount = { value: smallDose ? 0.001 : 0.01, unit: "mol" };
  }
  return { ...amount, concentration };
}

/** Dragging a reagent to glassware uses the same dose as its initial form. */
export function reagentDoseCommand(
  vessel: number,
  item: DoseItem,
  capacityMl: number,
  register: string,
): string {
  const { value, unit, concentration } = suggestedReagentDose(item, capacityMl, register);
  return solutionCommand(vessel, item.key, `${value}${unit}`, concentration);
}
