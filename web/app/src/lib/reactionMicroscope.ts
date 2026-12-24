import { isNetIonic, type NetIonic } from "./ionic";

export interface Precipitation {
  vessel: number;
  species: string;
  ionic: NetIonic | null;
}

export function precipitations(steps: readonly { events: unknown[]; ionic?: unknown }[]): Precipitation[] {
  return steps.flatMap((step) => {
    const equations = Array.isArray(step.ionic) ? step.ionic.filter(isNetIonic) : [];
    return step.events.flatMap((value) => {
      const event = value as Record<string, unknown> | null;
      if (event?.event !== "precipitated" || event.dry === true
        || typeof event.vessel !== "number" || typeof event.species !== "string"
        || typeof event.moles !== "number" || !(event.moles > 0)) return [];
      const { species, vessel } = event;
      const ionic = equations.find((equation) => equation.vessel === vessel
        && equation.basis === "precipitation"
        && equation.products.some((term) => term?.phase === "solid" && term.species === species));
      return [{ vessel, species, ionic: ionic ?? null }];
    });
  });
}
