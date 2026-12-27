import raw from "./starters.json";
import { customFlaskKind, type FlaskSize } from "./glassware";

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

/** All starter portions fit these three vessels. A pair receives each
 * dose before the shared clock advances, including the final catalyst. */
export const STARTER_GLASSES = ["beaker", "flask", "wide_flask"] as const;
export type StarterPreset = typeof STARTER_GLASSES[number] | "pair";
export type StarterChoice = StarterPreset | "custom" | "custom_pair";
export type FlaskDimensions = { mouth: number; neck: number; shoulder: number; capacity?: FlaskSize };
export type StarterGlass = StarterPreset | { kinds: readonly [string] | readonly [string, string] };

/** Snapshot both profiles before the first async command. Preview and replay
 * use these same labels, even if a slider changes while a dose is pending. */
export function starterGlass(choice: StarterChoice, a: FlaskDimensions, b: FlaskDimensions): StarterGlass {
  const kind = (f: FlaskDimensions) => customFlaskKind(f.mouth, f.neck, f.shoulder, f.capacity);
  if (choice === "custom_pair") return { kinds: [kind(a), kind(b)] };
  if (choice === "custom") return { kinds: [kind(a)] };
  return choice;
}

export function starterKinds(glass: StarterGlass): readonly string[] {
  if (typeof glass !== "string") return glass.kinds;
  return glass === "pair" ? ["flask", "wide_flask"] : [glass];
}

export function starterDoses(starter: Starter, ids: readonly number[]): string[][] {
  return starter.lines.map(line => {
    if (!line.startsWith("add v1 ")) throw new Error("Expected a single-vessel starter dose");
    return ids.map(id => line.replace(/^add v1 /, `add v${id + 1} `));
  });
}
