import { expect, it } from "vitest";
import type { Scene, ScriptResult } from "./host/EngineHost";
import { plotOptions, recordThermal, thermalSummary, thermalTrace, type Frame } from "./thermalHistory";

const scene = (elapsed_s: number, celsius: number, label = "beaker") => ({
  scene: 1, vessels: [{ id: 0, label, elapsed_s, temperature_k: 273.15 + celsius }],
}) as Scene;
const wait = (after: Scene, events: unknown[] = []): ScriptResult => ({
  scene: after, steps: [{ operator: { op: "wait" }, events, rendered: [] }],
});

it("keeps the addition peak at the same time as the initial reading and grades neither", () => {
  const start = scene(0, 25), hot = scene(0, 36.45), end = scene(300, 33.42);
  const added = recordThermal([], start, wait(hot), 3);
  const history = recordThermal(added, hot, wait(end), 4);
  const points = thermalTrace(history, 0, 4);
  expect(points.map(r => [r.step, r.seconds])).toEqual([[2, 0], [3, 0], [4, 300]]);
  expect(thermalSummary(points)?.high.step).toBe(3);
  expect(thermalSummary(points)?.last.celsius).toBeCloseTo(33.42);
  expect(thermalTrace(history, 0, 3)).toEqual(points.slice(0, 2));
});

it("adds split extents once and ignores gas, unrelated vessels and missing time", () => {
  const a = scene(2, 25), b = scene(12, 26);
  const event = { event: "reacted", reaction: "r", equation: "A → 2 B", seconds: 5, vessel: 0, moles: .01 };
  const events = [event, event, { ...event, event: "gas_produced" }, { ...event, vessel: 1 },
    { ...event, seconds: 0 }, { ...event, moles: NaN }, null];
  const run = (result: ScriptResult) => recordThermal([], a, result, 1).at(-1)!.readings[0]!.rates;
  expect(run(wait(b, events))).toEqual([{ reaction: "r", equation: "A → 2 B", mol: .02, molPerSecond: .002 }]);
  expect(run(wait(a, events))).toEqual([]);
  const batch = wait(b, events);
  batch.steps.push(batch.steps[0]!);
  expect(run(batch)).toEqual([]);
  expect(run({ scene: b, steps: [{ operator: {op: "add"}, rendered: [], events }] })).toEqual([]);
});

it("cuts traces at missing data, changed profiles, deletion and backwards clocks", () => {
  const start = scene(20, 25), end = scene(21, 28);
  for (const middle of [scene(10, 26), scene(20, 26, "tube"), scene(20, NaN),
    { scene: 1, vessels: [] } as Scene]) {
    const history = recordThermal([], start, wait(middle), 1);
    expect(thermalTrace(recordThermal(history, middle, wait(end), 2), 0, 2).map(p => p.step))
      .toEqual(middle.vessels[0]?.elapsed_s === 10 ? [1, 2] : [2]);
  }
});

it("bounds the live clock and drops a discarded future when branching", () => {
  let history: Frame[] = [];
  for (let i = 1; i <= 510; i++) history = recordThermal(history, scene(i-1, 25), wait(scene(i, 25)), i);
  expect(history.length).toBe(501);
  const branch = recordThermal(history, scene(500, 25), wait(scene(520, 20)), 501);
  expect(branch.at(-1)?.step).toBe(501);
  expect(thermalSummary(thermalTrace(branch, 0, 501))?.last.celsius).toBe(20);
  expect(thermalTrace(branch, 0, 502)).toEqual([]);
});

it("reports an intermediate hot excursion without assigning it the end time", () => {
  const change = (from: number, to: number) => ({ event: "temperature_changed", vessel: 0, from, to });
  const result = wait(scene(600, 25), [change(298.15, 350.15), change(350.15, 298.15),
    { ...change(298.15, 360), vessel: 1 }]);
  const points = thermalTrace(recordThermal([], scene(0, 25), result, 1), 0, 1);
  expect(points[1]!.excursionsC).toEqual([77]);
  expect(thermalSummary(points)?.high.celsius).toBe(25);
});

it("reports only measured pH, liquid volume and surface losses for the sampled vessel", () => {
  const end = scene(60, 25);
  end.vessels[0]!.badges = [{key: "ph", value: 0, confidence: "computed"}];
  end.vessels[0]!.liquid = {volume_l: .05} as NonNullable<Scene["vessels"][number]["liquid"]>;
  const e = {event: "vapour_carried", path: "surface", species: "ethanol", vessel: 0, moles: .001};
  const r = {event: "reacted", reaction: "r", equation: "A → B", vessel: 0, moles: .00012, seconds: 60};
  const result = wait(end, [e, e, {...e, vessel: 1}, {...e, path: "boiling"}, {...e, moles: NaN}, r]);
  const trace = thermalTrace(recordThermal([], scene(0, 26), result, 1), 0, 1);
  expect(trace[0]).toMatchObject({ph: null, liquidMl: null, surfaceLoss: []});
  expect(trace[1]).toMatchObject({ph: 0, liquidMl: 50, surfaceLoss: [{species: "ethanol", mol: .002}]});
  const plots = plotOptions(trace, "Evaporated");
  expect([...plots.values()][0]?.points).toEqual([[1, 2]]);
  expect(plots.get("surface:ethanol")?.points).toEqual([[1, 2000 / 60]]);
  result.steps.push(result.steps[0]!);
  expect(recordThermal([], scene(0, 26), result, 2).at(-1)?.readings[0]?.surfaceLoss).toEqual([]);
});

it("reports cooling and wall storage only for a single identified dose", () => {
  const start = scene(0, 25), end = scene(0, 0);
  end.vessels[0]!.calibrated_wall_j_per_k = 40;
  const event = { event: "energy_transferred", vessel: 0, heating: false, delivered_j: 10000, sensible_j: 5600 };
  const read = (events: unknown[]) => recordThermal([], start,
    { scene: end, steps: [{ operator: { op: "cool" }, events, rendered: [] }] }, 1)[1]!.readings[0]!.dose;
  expect(read([event, { ...event, vessel: 1 }])).toEqual({
    heating: false, delivered: 10000, sensible: 5600, other: 4400, wall: 1000, contents: 4600,
  });
  expect(read([event, event])).toBeUndefined();
  expect(read([{ ...event, sensible_j: undefined }])).toBeUndefined();
  expect(read([{ ...event, sensible_j: NaN }])).toBeUndefined();
  delete end.vessels[0]!.calibrated_wall_j_per_k;
  expect(read([event])?.wall).toBeUndefined();
  const automatic = { ...event, wall_capacity_j_per_k: 21.25 };
  expect(read([automatic])).toMatchObject({ wall: 531.25, contents: 5068.75 });
  expect(read([{ ...automatic, heating: true }])).toMatchObject({ wall: -531.25, contents: 6131.25 });
  for (const bad of [true, "1", null, -1, Infinity, NaN]) {
    expect(read([{ ...event, wall_capacity_j_per_k: bad }])?.wall).toBeUndefined();
  }
});
