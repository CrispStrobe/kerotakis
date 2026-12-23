import type { Suggestion, SuggestReply } from "./host/EngineHost";

/** Enough to choose from, few enough to read. */
export const IDEAS_WANTED = 4;
/** Four fizzes are one idea four times. */
export const PER_EFFECT = 2;

/** Whether `offer` adds something to `found`. */
export function worthShowing(found: readonly Suggestion[], offer: Suggestion): boolean {
  const same = found.filter((idea) => idea.effects[0] === offer.effects[0]).length;
  return found.length < IDEAS_WANTED && same < PER_EFFECT;
}

/**
 * Ask the engine for ideas one trial at a time, telling `onfound` as each
 * arrives, until there are enough, the menu ends or `cancelled` says so.
 */
export async function findIdeas(
  ask: (index: number) => Promise<SuggestReply>,
  carried: (key: string) => boolean,
  onfound: (ideas: Suggestion[]) => void,
  cancelled: () => boolean,
): Promise<Suggestion[]> {
  let found: Suggestion[] = [];
  for (let index = 0; found.length < IDEAS_WANTED && !cancelled(); index += 1) {
    const { done, suggestion } = await ask(index);
    if (done || cancelled()) break;
    if (suggestion && carried(suggestion.key) && worthShowing(found, suggestion)) {
      found = [...found, suggestion];
      onfound(found);
    }
  }
  return found;
}
