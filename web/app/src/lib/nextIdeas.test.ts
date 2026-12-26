import { describe, expect, it } from "vitest";
import type { SuggestedEffect, Suggestion } from "./host/EngineHost";
import { findIdeas, IDEAS_WANTED } from "./nextIdeas";
import { STARTERS, starterDoses, starterKeys, startersFor } from "./starters";

const idea = (key: string, effect: SuggestedEffect): Suggestion => ({
  key,
  line: `add v1 ${key} 1g`,
  effects: [effect],
  slow: false,
});
const menu = (items: (Suggestion | null)[]) => async (index: number) =>
  index < items.length
    ? { done: false, suggestion: items[index] ?? null }
    : { done: true, suggestion: null };

describe("next ideas", () => {
  it("skips what does nothing and what the shelf does not carry", async () => {
    const found = await findIdeas(
      menu([null, idea("a", "fizz"), idea("missing", "solid"), idea("b", "colour")]),
      (key) => key !== "missing",
      () => {},
      () => false,
    );
    expect(found.map((i) => i.key)).toEqual(["a", "b"]);
  });

  it("does not offer the same thing many times over, and stops when full", async () => {
    let asked = 0;
    const items = [
      ...["a", "b", "c"].map((k) => idea(k, "fizz")),
      ...["d", "e", "f"].map((k) => idea(k, "colour")),
      idea("g", "heat"),
    ];
    const found = await findIdeas(
      (index) => ((asked = index), menu(items)(index)),
      () => true,
      () => {},
      () => false,
    );
    expect(found.map((i) => i.key)).toEqual(["a", "b", "d", "e"]);
    expect(found).toHaveLength(IDEAS_WANTED);
    expect(asked).toBe(4);
  });

  it("stops asking once cancelled", async () => {
    let asked = 0;
    await findIdeas(
      async () => ((asked += 1), { done: false, suggestion: null }),
      () => true,
      () => {},
      () => asked >= 3,
    );
    expect(asked).toBe(3);
  });
});

describe("starters", () => {
  it("are offered only when the shelf carries all of their bottles", () => {
    const all = STARTERS.flatMap(starterKeys).map((key) => ({ key }));
    expect(startersFor(all)).toHaveLength(STARTERS.length);
    expect(startersFor(all.filter((item) => item.key !== "white_vinegar_5_percent")).map((s) => s.id))
      .not.toContain("volcano");
    expect(startersFor([])).toEqual([]);
  });

  it("put everything into the first beaker", () => {
    for (const line of STARTERS.flatMap((s) => s.lines)) expect(line).toMatch(/^add v1 \S+ [\d.]+(mL|g)$/);
  });
});

it("pairs matching starter doses by reagent, even when vessel ids have gaps", () => {
  for (const starter of STARTERS) {
    expect(starterDoses(starter, [0]).flat()).toEqual(starter.lines);
    const pairs = starterDoses(starter, [1, 4]);
    expect(pairs).toHaveLength(starter.lines.length);
    for (const [index, lines] of pairs.entries()) {
      expect(lines).toEqual(["v2", "v5"].map(id => starter.lines[index]!.replace("v1", id)));
    }
  }
});
