import { describe, expect, it } from "vitest";
import { recordFoam, type FoamTrace } from "./foamTrace";

const sample = (seconds: number, heightCm: number, outsideMl = 0, id = 0) => ({
  id, label: "flask_18_30_45", boundary: "open", elapsed_s: seconds,
  foam: heightCm || outsideMl ? {
    volume_liters: .05 + outsideMl / 1000, trapped_gas_liters: .04,
    height_cm: heightCm, overflow_liters: outsideMl / 1000,
  } : null,
});

describe("foam observations use the vessel clock", () => {
  it("adds no fictitious baseline and replaces same-time readings immutably", () => {
    expect(recordFoam([], [sample(0, 0)], 1)).toEqual([]);
    const first = recordFoam([], [sample(0, 2)], 2);
    const dose = recordFoam(first, [sample(0, 6, 125)], 3);
    expect(first[0]!.points).toEqual([{ seconds: 0, heightCm: 2, outsideMl: 0 }]);
    expect(dose[0]!.points).toEqual([{ seconds: 0, heightCm: 6, outsideMl: 125 }]);
    const later = recordFoam(dose, [sample(3.75, 4, 25)], 4);
    expect(later[0]!.points[1]).toEqual({ seconds: 3.75, heightCm: 4, outsideMl: 25 });
  });

  it("records one terminal zero and starts a new head separately", () => {
    let traces = recordFoam([], [sample(3, 5)], 1);
    traces = recordFoam(traces, [sample(7, 0)], 2);
    traces = recordFoam(traces, [sample(8, 0)], 3);
    expect(traces[0]!.points.map(p => p.seconds)).toEqual([3, 7]);
    traces = recordFoam(traces, [sample(12, 4)], 4);
    expect(traces[0]!.points).toEqual([{ seconds: 12, heightCm: 4, outsideMl: 0 }]);
    expect(recordFoam(traces, [sample(12, 0)], 5)).toEqual([]);
  });

  it("keeps vessel identity through sorting, skips sealed spill and discards removed glasses", () => {
    const first = recordFoam([], [sample(1, 2), sample(0, 3, 0, 1)], 3);
    const second = recordFoam(first, [{ ...sample(2, 1, 50, 1), boundary: "sealed" }, sample(2, 5)], 4);
    expect(second[0]!.points.map(p => p.heightCm)).toEqual([3, 1]);
    expect(second[0]!.points[1]!.outsideMl).toBe(0);
    expect(second[1]!.points.map(p => p.heightCm)).toEqual([2, 5]);
    const removed = recordFoam(second, [sample(3, 2)], 5);
    expect(removed.map(t => t.id)).toEqual([0]);
    expect(recordFoam(removed, [], 0)).toEqual([]);
  });

  it("does not splice a new profile, rewound history or reset clock onto a previous run", () => {
    const first = recordFoam([], [sample(3, 4)], 4);
    expect(recordFoam(first, [sample(5, 6)], 3)[0]!.points).toHaveLength(1);
    expect(recordFoam(first, [sample(1, 6)], 5)[0]!.points).toHaveLength(1);
    const changed = recordFoam(first, [{ ...sample(8, 6), label: "flask_32_30_45" }], 5);
    expect(changed[0]!.points.map(p => p.seconds)).toEqual([8]);
    expect(recordFoam(first, [sample(0, 0)], 0)).toEqual([]);
  });

  it("does not plot fabricated values for missing or non-finite readings", () => {
    expect(recordFoam([], [{ ...sample(0, 2), elapsed_s: undefined }], 2)).toEqual([]);
    expect(recordFoam([], [sample(-1, 4), sample(0, NaN, 1), sample(0, 4, Infinity)], 2)).toEqual([]);
    expect(recordFoam([], [sample(1, 0, 25)], 3)[0]!.points[0]!.outsideMl).toBe(25);
  });

  it("bounds long runs and distinguishes truncation from the start of the reaction", () => {
    let traces: FoamTrace[] = [];
    for (let i = 0; i <= 1050; i++) traces = recordFoam(traces, [sample(i, 2)], i);
    expect(traces[0]!.points).toHaveLength(1000);
    expect(traces[0]!.truncated).toBe(true);
    expect(traces[0]!.points[0]!.seconds).toBe(51);
    expect(traces[0]!.points.at(-1)!.seconds).toBe(1050);
  });
});
