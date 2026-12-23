import raw from "./starters.json";

/** One-tap openings for an empty bench. `expect` is what the engine test
 * (`crates/kerotakis-phreeqc/tests/suggestions.rs`) holds each one to. */
export interface Starter {
  id: string;
  title: string;
  icon: "fizz" | "foam" | "colour";
  lines: string[];
  expect: string[];
}

export const STARTERS: readonly Starter[] = raw as Starter[];

/** What a starter takes from the shelf. */
export function starterKeys(starter: Starter): string[] {
  return starter.lines.map((line) => line.split(" ")[2] ?? "");
}

/** Only starters whose every bottle this shelf carries. */
export function startersFor(shelf: readonly { key: string }[]): Starter[] {
  const keys = new Set(shelf.map((item) => item.key));
  return STARTERS.filter((starter) => starterKeys(starter).every((key) => keys.has(key)));
}
