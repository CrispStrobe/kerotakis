import { describe, expect, it } from "vitest";
import { compareFoam, readRecording, type Recording } from "./foamResiduals";
import { recordFoam, tracePath } from "./foamTrace";

const label = "flask_18_30_45";
const model = { id: 0, label, points: [
  { seconds: 0, heightCm: 2, outsideMl: 0 },
  { seconds: 2, heightCm: 10, outsideMl: 60 },
  { seconds: 6, heightCm: 2, outsideMl: 0 },
] };
const meta = "# source=synthetic fixture\n# conditions=linear segments\n# vessel=" + label + "\n";
const header = "time_s,height_cm,outside_ml\n";
const read = (rows: string) => readRecording(meta + header + rows, label, 12.5);

describe("illustrative traces are regression data only", () => {
  it("brackets each first spill on its native clock, independently of volume sampling", () => {
    for (const volume of ["", "0", "10"]) {
      const rec = read("0,2,0\n1,6," + volume + "\n2,10,60").value!;
      expect(compareFoam(model, rec)!.predicted.rimIntervalS).toEqual([0, 2]);
    }
    const observed = readRecording(meta + "time_s,height_cm,outside_ml,overflow\n" +
      "0,2,,no\n1,6,,yes\n2,10,,", label, 12.5).value!;
    const report = compareFoam(model, observed)!;
    expect(report.measured.rimIntervalS).toEqual([0, 1]);
    expect(report.predicted.rimIntervalS).toEqual([0, 2]);
    expect(report.outsideRmseMl).toBeNull();
    expect(report.rows[1]!.actual.outsideMl).toBeNull();
    for (const row of ["1,6,0,yes", "1,6,2,no", "1,6,,maybe"]) {
      expect(readRecording(meta + "time_s,height_cm,outside_ml,overflow\n0,2,,no\n" + row, label, 12.5).issue).toBe("rows");
    }
  });

  it("never relabels a later burst as first when the first event is censored", () => {
    const second = { ...model, points: [...model.points, { seconds: 8, heightCm: 9, outsideMl: 20 }] };
    const clip = read("6,2,0\n8,9,20").value!;
    expect(compareFoam(second, clip)!.predicted.rimIntervalS).toBeNull();
    expect(compareFoam({ ...second, points: second.points.slice(2), truncated: true }, clip)!
      .predicted.rimIntervalS).toBeNull();
    const late = { ...model, points: model.points.map(p => ({ ...p, seconds: p.seconds + 2 })) };
    expect(compareFoam(late, read("0,2,1\n2,2,0\n4,10,60").value!)!.measured.rimIntervalS).toBeNull();
  });

  it("does not rewrite earlier readings when another dose is added at the current tick", () => {
    const at = (seconds: number, height_cm: number, overflow_liters = 0) => ({
      id: 0, label, boundary: "open", elapsed_s: seconds,
      foam: { height_cm, overflow_liters, volume_liters: .1, trapped_gas_liters: .085 },
    });
    const initial = recordFoam([], [at(0, 4)], 1);
    const drained = recordFoam(initial, [at(10, 2)], 2);
    const dose = recordFoam(drained, [at(10, 7, .01)], 3);
    const final = recordFoam(dose, [at(10, 8, .03)], 4)[0]!;
    const clip = read("0,4,0\n5,3,0\n10,8,30").value!;
    const report = compareFoam(final, clip)!;
    expect(report.heightRmseCm).toBe(0);
    expect(report.outsideRmseMl).toBe(0);
    expect(report.predicted.rimIntervalS).toEqual([10, 10]);
    expect(tracePath(final.points).map(p => [p.seconds, p.heightCm])).toEqual([[0, 4], [10, 2], [10, 8]]);
    expect(drained[0]!.points.at(-1)).toEqual({ seconds: 10, heightCm: 2, outsideMl: 0 });
    const removed = recordFoam(recordFoam(initial, [at(10, 4)], 2), [at(10, 1)], 3)[0]!;
    expect(compareFoam(removed, read("0,4,0\n10,1,0").value!)!.predicted.halfHeightS).toBe(10);
  });

  it("uses the recording clock, brackets overflow and preserves missing measurements", () => {
    const clip = readRecording(meta + "# fps=25\nframe,height_cm,outside_ml\n0,2,0\n25,5,\n50,9,55\n150,1,0\n175,0,0", label, 12.5);
    expect(clip.value?.points[1]).toEqual({ seconds: 1, heightCm: 5, outsideMl: null });
    const report = compareFoam(model, clip.value!)!;
    expect(report.excluded).toBe(1);
    expect(report.rows).toHaveLength(4);
    expect(report.rows[1]!.outsideErrorMl).toBeNull();
    expect(report.measured.rimIntervalS).toEqual([0, 2]);
    expect(report.predicted.rimIntervalS).toEqual([0, 2]);
    expect(report.heightRmseCm).toBeCloseTo(Math.sqrt(.75));
    expect(report.outsideRmseMl).toBeCloseTo(5 / Math.sqrt(3));
    expect(report.peakErrorCm).toBe(1);
    expect(report.halfHeightErrorS).toBeCloseTo(.25);
  });

  it("does not invent overflow times or a half height from censored traces", () => {
    const partial = read("1,6,30\n2,10,60\n3,9,")!;
    const report = compareFoam(model, partial.value!)!;
    expect(report.predicted.rimIntervalS).toBeNull();
    expect(report.measured.rimIntervalS).toBeNull();
    expect(report.halfHeightErrorS).toBeNull();
    const heights = read("0,2,\n2,10,\n6,2,").value!;
    expect(compareFoam(model, heights)?.outsideRmseMl).toBeNull();
    expect(compareFoam(model, heights)?.heightRmseCm).toBe(0);
  });

  it("rejects a mismatched vessel and excludes times outside the model", () => {
    const late: Recording = read("6,2,\n7,1,").value!;
    expect(compareFoam(model, late)).toBeNull();
    expect(readRecording(meta + header + "0,0,\n2,8,", "beaker", 12.5).issue).toBe("shape");
    expect(readRecording(header + "0,0,\n2,8,", label, 12.5).issue).toBe("metadata");
  });

  it.each(["1,2,0", "1,2,0\n1,4,0", "2,2,\n0,0,", "0,13,\n1,1,", "0,-1,\n2,1,",
    "0,NaN,0\n1,1,", "0,1,-1\n1,2,", "0,1,0,4\n1,2,3"])("rejects ambiguous observations %s", rows => {
    expect(read(rows).issue).toBe("rows");
  });
});
